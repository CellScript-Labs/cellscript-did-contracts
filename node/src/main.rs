// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript iCKB research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

fn user() -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":SECP,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

fn witness(signature: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::copy_from_slice(signature)).pack()).build().as_slice().to_vec()
}

// Each signed transaction has one secp input in its group and commits all extra witnesses.
fn sign(tx: &mut Value, index: usize, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(rpc.inputs.len() == 1 && !rpc.witnesses.is_empty() && index == 0);
    let packed: packed::Transaction = rpc.into();
    let empty = witness(&[0; 65]);
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    preimage.extend((empty.len() as u64).to_le_bytes());
    preimage.extend(empty);
    for extra in packed.witnesses().into_iter().skip(1) {
        let raw = extra.raw_data();
        preimage.extend((raw.len() as u64).to_le_bytes());
        preimage.extend(raw.as_ref());
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][index] = json!(hex0x(&witness(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";

const FUND: u64 = 300 * SHANNONS;
const MAX_WAIT: u64 = 12;
const MODES: [(&str, usize); 2] = [("rust", 1), ("native", 2)];
fn binaries(root: &Path, research: bool) -> Result<Vec<Vec<u8>>> {
    let file = if research { "target/admission-review/verify.elf" } else { "target/artifacts/verify.elf" };
    let bins = ["target/reference/live-config-cell-type", "target/reference/live-apply-register-cell-type", file]
        .map(|name| fs::read(root.join(name)))
        .into_iter()
        .collect::<std::io::Result<Vec<_>>>()?;
    let saved: Value = serde_json::from_slice(&fs::read(root.join("docs/results.json"))?)?;
    for (i, elf) in bins.iter().enumerate() {
        let digest = sha256_hex(elf);
        match i {
            0 => ensure!(
                include_str!("../../docs/reference.sha256")
                    .lines()
                    .any(|l| l == format!("{}  target/reference/live-config-cell-type", &digest[2..]))
            ),
            1 => ensure!(saved["verify"]["rust"]["elf_sha256"] == digest[2..]),
            _ if research => {
                let frozen: Value = serde_json::from_slice(&fs::read(root.join("target/admission-review/compiled.json"))?)?;
                ensure!(frozen["verify"]["elf_sha256"] == digest);
            }
            _ => ensure!(saved["verify"]["cellscript"]["elf_sha256"] == digest[2..]),
        }
    }
    Ok(bins)
}
fn profile(k: &str) -> String {
    let v: Value = serde_json::from_str(include_str!("../../docs/profiles.json")).unwrap();
    v[k].as_str().unwrap().to_string()
}
fn local(k: &str) -> &str {
    include_str!("../../scripts/local.env")
        .lines()
        .find_map(|s| s.split_once('=').filter(|(key, _)| *key == k).map(|(_, v)| v))
        .unwrap()
}
fn admin() -> (SecretKey, Value) {
    // Public local integration fixture only. Never a real asset key.
    let key = SecretKey::from_byte_array(&[0x37; 32]).unwrap();
    (key, json!({"code_hash":local("SUPER_CODE_HASH"),"hash_type":"type","args":local("SUPER_ARGS")}))
}
fn code_id(tx: &Value) -> Result<Value> {
    let first: packed::CellInput = serde_json::from_value::<ckb_jsonrpc_types::CellInput>(tx["inputs"][0].clone())?.into();
    let args = ckb_hash_hex(&[first.as_slice(), &0u64.to_le_bytes()].concat());
    let id = json!({"code_hash":format!("0x{:0>64}","545950455f4944"),"hash_type":"type","args":args});
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(id.clone())?.into();
    ensure!(
        hex0x(script.calc_script_hash().as_slice()) == local("CONFIG_CELL_TYPE_ID"),
        "different first mining reward on this chain"
    );
    Ok(id)
}
fn deploy(net: &mut CkbDevnet, base: &str, code: &[Vec<u8>], wallet: &Value) -> Result<Value> {
    let always = always_success_lock("0x");
    let (_, master) = admin();
    let mut outputs: Vec<_> = code.iter().map(|elf| output((elf.len() as u64 + 200) * SHANNONS, &master)).collect();
    outputs.push(output(2001 * SHANNONS, &master));
    for _ in MODES {
        outputs.push(output(FUND, wallet));
    }
    let need = code.iter().map(|e| (e.len() as u64 + 200) * SHANNONS).sum::<u64>() + 2001 * SHANNONS + 2 * FUND;
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - need - SHANNONS, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(base)])?;
    tx["outputs"][0]["type"] = code_id(&tx)?;
    for (i, elf) in code.iter().enumerate() {
        tx["outputs_data"][i] = json!(hex0x(elf));
    }
    commit(net, &tx, "deploy, assign Type ID and fund")
}
fn dep(parent: &Value, i: u64) -> Result<Value> {
    Ok(json!({"dep_type":"code","out_point":out_point(committed_transaction_hash(parent)?,i)}))
}
fn group(hash: &str) -> Value {
    json!({"dep_type":"dep_group","out_point":out_point(hash,0)})
}
fn configure(deployment: &Value, groups: &str) -> Result<Value> {
    let (_, master) = admin();
    let mut cells = vec![];
    for (kind, amount) in [(104u32, 1500), (101, 500)] {
        let mut out = output(amount * SHANNONS, &master);
        out["type"] = json!({"code_hash":local("CONFIG_CELL_TYPE_ID"),"hash_type":"type","args":hex0x(&kind.to_le_bytes())});
        cells.push(out);
    }
    let mut schedule = decode_hex(&profile("schedule"))?;
    schedule[17..21].copy_from_slice(&(MAX_WAIT as u32).to_le_bytes());
    transaction(
        &[input(deployment, 3)],
        cells,
        vec![profile("main"), hex0x(&schedule)],
        vec![group(groups), dep(deployment, 0)?],
        vec!["0x".into(), profile("config")],
        vec![],
    )
}
struct Trial<'a> {
    deploy: &'a Value,
    config: &'a Value,
    groups: &'a str,
    program: usize,
    hash: &'a str,
}
impl Trial<'_> {
    fn slot(&self) -> usize {
        3 + self.program
    }
    fn wallet(&self) -> &Value {
        &self.deploy["tx"]["outputs"][self.slot()]["lock"]
    }
    fn transition(&self, parent: Option<&Value>) -> Result<Value> {
        let refund = parent.is_some();
        let mut out = output(FUND - (if refund { 2 } else { 1 }) * SHANNONS, self.wallet());
        let mut payload = "0x".to_string();
        let mut deps = vec![group(self.groups), dep(self.deploy, self.program as u64)?, dep(self.config, 0)?];
        if refund {
            deps.push(dep(self.config, 1)?);
        } else {
            out["type"] = json!({"code_hash":self.hash,"hash_type":"data2","args":"0x"});
            let args = decode_hex(self.wallet()["args"].as_str().context("wallet")?)?;
            payload = ckb_hash_hex(&[args.as_slice(), b"example.bit"].concat());
        }
        let previous = if let Some(receipt) = parent { input(receipt, 0) } else { input(self.deploy, self.slot() as u64) };
        let mut witnesses = vec!["0x".into()];
        if self.program == 1 {
            witnesses.push(profile(if refund { "refund" } else { "apply" }));
        }
        let mut tx = transaction(&[previous], vec![out], vec![payload], deps, witnesses, vec![])?;
        if refund {
            tx["inputs"][0]["since"] = json!(format!("0x{:x}", (1u64 << 63) | MAX_WAIT));
        }
        Ok(tx)
    }
    fn controls(&self, unsigned: &Value, refund: bool) -> Vec<(&'static str, Value, &'static str, &str, i8)> {
        let mut missing = unsigned.clone();
        missing["cell_deps"].as_array_mut().unwrap().pop();
        if !refund {
            let mut short = unsigned.clone();
            short["outputs_data"][0] = json!(hex0x(&[0xff; 31]));
            return vec![
                ("short commitment", short, "Outputs[0].Type", self.hash, 7),
                ("missing main configuration", missing, "Outputs[0].Type", self.hash, 12),
            ];
        }
        let mut early = unsigned.clone();
        early["inputs"][0]["since"] = json!(format!("0x{:x}", (1u64 << 63) | (MAX_WAIT - 1)));
        let mut short = unsigned.clone();
        short["outputs"][0]["capacity"] = json!(format!("0x{:x}", FUND - 2 * SHANNONS - 1));
        let mut redirect = unsigned.clone();
        redirect["outputs"][0]["lock"] = admin().1;
        vec![
            ("missing owner signature", unsigned.clone(), "Inputs[0].Lock", SECP, -2),
            ("missing refund schedule", missing, "Inputs[0].Type", self.hash, 12),
            ("incorrect relative height", early, "Inputs[0].Type", self.hash, 63),
            ("one shannon short", short, "Inputs[0].Type", self.hash, 64),
            ("redirect", redirect, "Inputs[0].Type", self.hash, 64),
        ]
    }
}
fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>]) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("groups")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (key, wallet) = user()?;
    let mut deployment = deploy(net, cellbase, code, &wallet)?;
    let mut setup = configure(&deployment, groups)?;
    sign(&mut setup, 0, &admin().0)?;
    let config = commit(net, &setup, "signed configuration")?;
    let mut trials = json!({});
    for (name, program) in MODES {
        let hash = ckb_hash_hex(&code[program]);
        let t = Trial { deploy: &deployment, config: &config, groups, program, hash: &hash };
        let mut stages = vec![];
        let mut denied = vec![];
        for phase in ["apply", "refund"] {
            let mut tx = t.transition(stages.last())?;
            for (label, mut bad, source, digest, exit) in t.controls(&tx, phase == "refund") {
                if exit != -2 {
                    sign(&mut bad, 0, &key)?;
                }
                let mut r = net.dry_run_rejects(&bad, label, Some(source), Some(digest), Some(exit.into()))?;
                r["tx"] = bad;
                denied.push(r);
            }
            sign(&mut tx, 0, &key)?;
            if phase == "refund" {
                for _ in 0..MAX_WAIT {
                    net.rpc("generate_block", vec![])?;
                }
            }
            stages.push(commit(net, &tx, &format!("{name} {phase}"))?);
        }
        trials[name] = json!({"stages":stages,"rejections":denied});
    }
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(
        json!({"deployment":deployment,"configuration":config,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":trials}),
    )
}
fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let research = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--admission") => true,
        _ => bail!("unknown deployment"),
    };
    let code = binaries(Path::new("."), research)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run = run(&mut net, &genesis, &code)?;
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
