// SPDX-License-Identifier: MIT
//! Recover wallet signatures, rebuild commitments and replay every signed path.
//! Adapted from the MIT iCKB local replay utilities, see NOTICE.md.
use super::*;
use cost_measurement::{CycleObservation, measure_group};
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

pub(super) fn verify_signature(receipt: &Value, index: usize, source: &Value, output: usize) -> Result<()> {
    let tx = &receipt["tx"];
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(tx["inputs"][index]["previous_output"] == out_point(committed_transaction_hash(source)?, output as u64));
    ensure!(packed.raw().inputs().len() == 1 && !packed.witnesses().is_empty());
    let witness_args = packed::WitnessArgs::from_slice(&packed.witnesses().get(index).unwrap().raw_data())?;
    let bytes = witness_args.lock().to_opt().context("signature missing")?.raw_data();
    ensure!(bytes.len() == 65 && witness_args.as_slice() == witness(&bytes));
    let sig = RecoverableSignature::from_compact(&bytes[..64], RecoveryId::try_from(i32::from(bytes[64]))?)?;
    let placeholder = witness(&[0; 65]);
    let mut data = packed.calc_tx_hash().as_slice().to_vec();
    data.extend((placeholder.len() as u64).to_le_bytes());
    data.extend(placeholder);
    for extra in packed.witnesses().into_iter().skip(1) {
        let raw = extra.raw_data();
        data.extend((raw.len() as u64).to_le_bytes());
        data.extend(raw.as_ref());
    }
    let digest = Message::from_digest(ckb_hash(&data));
    let public = Secp256k1::new().recover_ecdsa(&digest, &sig)?;
    let lock = &source["tx"]["outputs"][output]["lock"];
    let admin = source["tx"]["outputs"].as_array().unwrap().len() == 7 && output == 3;
    ensure!(lock["hash_type"] == if admin { "type" } else { "data" });
    ensure!(lock["args"] == hex0x(&ckb_hash(&public.serialize())[..20]));
    ensure!(lock["code_hash"] == if admin { local("SUPER_CODE_HASH") } else { SECP });
    Ok(())
}

pub(super) fn unpack(raw: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(raw.clone())?.into())
}

pub(super) fn insert(vm: &mut Vm, raw: &Value, receipt: &Value) -> Result<packed::Transaction> {
    let tx = unpack(raw)?;
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    for (i, cell) in tx.raw().outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), u32::try_from(i)?);
        ensure!(vm.get_cell(&out).is_none());
        let data = tx.raw().outputs_data().get(i).context("output data")?.raw_data();
        vm.create_cell_with_out_point(out, cell, data);
    }
    Ok(tx)
}

use ckb_testtool::{ckb_chain_spec::ChainSpec, ckb_script::ScriptGroupType, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis =
        ChainSpec::load_from(&resource).and_then(|spec| spec.build_genesis()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}

fn replay_groups(vm: &Vm, name: &str, receipt: &Value, tx: &TransactionView) -> Result<()> {
    let total = vm.verify_tx(tx, LIMIT)?;
    ensure!(receipt["cycles"] == format!("0x{total:x}"));
    let mut costs = Vec::new();
    let mut inputs = Vec::new();
    let mut locks = Vec::new();
    for input in tx.inputs() {
        let cell = vm.get_cell(&input.previous_output()).context("parent cell")?.0;
        if !locks.contains(&cell.lock()) {
            locks.push(cell.lock());
        }
        inputs.push(cell);
    }
    let mut types = Vec::new();
    for cell in inputs.into_iter().chain(tx.outputs()) {
        if let Some(script) = cell.type_().to_opt()
            && !types.contains(&script)
        {
            types.push(script);
        }
    }
    let groups = locks.iter().map(|s| (s, ScriptGroupType::Lock)).chain(types.iter().map(|s| (s, ScriptGroupType::Type)));
    for (script, role) in groups {
        let measured = measure_group(vm, tx, script, role, LIMIT);
        let CycleObservation::Measured { cycles, exit_code: 0 } = measured.observation else {
            bail!("unexpected {name} group result {measured:?}");
        };
        costs.push(cycles);
    }
    ensure!(costs.iter().sum::<u64>() == total);
    eprintln!("{name} {} {costs:?} = {total}", receipt["tx_hash"]);
    Ok(())
}

fn matches_body(tx: &Value, mut expected: Value) -> Result<()> {
    expected["witnesses"][0] = tx["witnesses"][0].clone();
    ensure!(*tx == expected, "unexpected transaction body or extra witness");
    Ok(())
}
fn verify_rejections(vm: &Vm, t: &Trial, trial: &Value) -> Result<()> {
    let records = trial["rejections"].as_array().context("rejections")?;
    let mut seen = 0;
    for refund in [false, true] {
        let prev = &trial["stages"][0];
        let fresh = t.transition(refund.then_some(prev))?;
        for (label, expected, source, hash, exit) in t.controls(&fresh, refund) {
            let receipt = records.get(seen).context("missing rejection")?;
            seen += 1;
            ensure!(receipt["label"] == label && receipt["status"] == "rejected" && receipt["matched_expected"] == true);
            ensure!(receipt["expected"] == json!({"source":source,"data_hash":hash,"error_code":exit}));
            let reason = receipt["reason"].as_str().context("failure evidence")?;
            ensure!(
                reason.contains(source) && reason.contains(&hash[2..]) && reason.contains(&format!("error code {exit} "))
            );
            let tx = &receipt["tx"];
            if exit == -2 {
                ensure!(*tx == expected);
            } else {
                matches_body(tx, expected)?;
                let (origin, slot) = if refund { (prev, 0) } else { (t.deploy, t.slot()) };
                verify_signature(receipt, 0, origin, slot)?;
            }
            let transaction = unpack(tx)?.into_view();
            let orig = vm.get_cell(&transaction.inputs().get(0).unwrap().previous_output()).context("input cell")?.0;
            let (script, role) = match source {
                "Outputs[0].Type" => {
                    (transaction.outputs().get(0).unwrap().type_().to_opt().context("output Type")?, ScriptGroupType::Type)
                }
                "Inputs[0].Type" => (orig.type_().to_opt().context("input Type")?, ScriptGroupType::Type),
                "Inputs[0].Lock" => (orig.lock(), ScriptGroupType::Lock),
                _ => bail!("unexpected location"),
            };
            ensure!(hex0x(script.code_hash().as_slice()) == hash);
            let group = measure_group(vm, &transaction, &script, role, LIMIT);
            ensure!(matches!(group.observation,CycleObservation::Measured{exit_code,..} if exit_code==exit));
            ensure!(vm.verify_tx(&transaction, LIMIT).is_err());
        }
    }
    ensure!(records.len() == seen);
    Ok(())
}
fn replay(report: &Value, research: bool) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let run = &report["run"];
    let revision = include_str!("../ckb.rev").trim();
    ensure!(
        report["revision"] == revision
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7]))
    );
    ensure!(decode_hex(report["binary_sha256"].as_str().context("binary")?)?.len() == 32);
    let mut vm = genesis(root, &report["network"], run)?;
    let groups = run["genesis_dep_groups"].as_str().context("dep groups")?;
    let code = binaries(root, research)?;
    let hashes: Vec<_> = code.iter().map(|v| ckb_hash_hex(v)).collect();
    let deployment = &run["deployment"];
    let mut raw = deployment["tx"].clone();
    for (i, elf) in code.iter().enumerate() {
        ensure!(raw["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        raw["outputs_data"][i] = json!(hex0x(elf));
        let mut expected = output((elf.len() as u64 + 200) * SHANNONS, &admin().1);
        if i == 0 {
            expected["type"] = code_id(&raw)?;
        }
        ensure!(raw["outputs"][i] == expected);
    }
    let owner = &raw["outputs"][4]["lock"];
    ensure!(owner["code_hash"] == SECP && owner["hash_type"] == "data");
    ensure!(raw["outputs"].as_array().context("outputs")?.len() == 7);
    ensure!(raw["outputs"][3] == output(2001 * SHANNONS, &admin().1));
    for i in [4, 5] {
        ensure!(raw["outputs"][i] == output(FUND, owner));
    }
    let mut height = block(deployment, &insert(&mut vm, &raw, deployment)?.into_view())?.number();
    let config = &run["configuration"];
    matches_body(&config["tx"], configure(deployment, groups)?)?;
    verify_signature(config, 0, deployment, 3)?;
    let setup = insert(&mut vm, &config["tx"], config)?.into_view();
    let header = block(config, &setup)?;
    ensure!(header.number() > height);
    height = header.number();
    replay_groups(&vm, "configuration", config, &setup)?;
    ensure!(run["trials"].as_object().context("trials")?.len() == MODES.len());
    for (name, program) in MODES {
        let t = Trial { deploy: deployment, config, groups, program, hash: &hashes[program] };
        let trial = &run["trials"][name];
        let stages = trial["stages"].as_array().context("stages")?;
        ensure!(stages.len() == 2);
        for (i, stage) in stages.iter().enumerate() {
            let (origin, slot) = if i == 0 { (deployment, t.slot()) } else { (&stages[0], 0) };
            matches_body(&stage["tx"], t.transition((i == 1).then_some(origin))?)?;
            verify_signature(stage, 0, origin, slot)?;
            let tx = insert(&mut vm, &stage["tx"], stage)?.into_view();
            let header = block(stage, &tx)?;
            ensure!(header.number() >= height + if i == 0 { 1 } else { MAX_WAIT });
            height = header.number();
            replay_groups(&vm, &format!("{name}/{i}"), stage, &tx)?;
        }
        verify_rejections(&vm, &t, trial)?;
    }
    Ok(())
}
#[test]
fn replay_saved_chain() -> Result<()> {
    let research = std::env::var_os("DID_RESEARCH").is_some();
    let dir = std::env::var("RUN_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../docs").into());
    let report: Value = serde_json::from_slice(&fs::read(Path::new(&dir).join("signed.json"))?)?;
    replay(&report, research)?;
    for path in [
        "/run/deployment/tx/outputs_data/2/sha256",
        "/run/configuration/tx/outputs_data/1",
        "/run/trials/rust/stages/1/tx/witnesses/1",
        "/run/trials/native/stages/0/tx/witnesses/0",
        "/run/trials/native/stages/1/tx/inputs/0/since",
        "/run/trials/rust/rejections/0/tx/outputs_data/0",
        "/run/trials/native/stages/1/header/transactions_root",
    ] {
        let mut alter = report.clone();
        *alter.pointer_mut(path).context("mutation path")? = Value::Null;
        ensure!(replay(&alter, research).is_err(), "accepted altered field {path}");
    }
    Ok(())
}
