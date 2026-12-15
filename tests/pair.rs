// SPDX-License-Identifier: MIT
//! Independent, deterministic application and refund groups.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
use cellscript_did_contracts::sha;
use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs};
const MAX_CYCLES: u64 = 100_000_000;
const UNIT: u64 = 100_000_000;

fn cell(lock: &packed::Script, ty: Option<packed::Script>, capacity: u64) -> packed::CellOutput {
    packed::CellOutput::new_builder().lock(lock.clone()).type_(ty.pack()).capacity(capacity).build()
}

fn fixture_hash(ctx: &Context, tx: &TransactionView, selected: &packed::Script, point: &packed::OutPoint) -> String {
    let neutral = |c: packed::CellOutput| {
        let placeholder = packed::Script::new_builder().args(selected.args()).build();
        if c.lock() == *selected {
            c.as_builder().lock(placeholder).build()
        } else if c.type_().to_opt().as_ref() == Some(selected) {
            c.as_builder().type_(Some(placeholder).pack()).build()
        } else {
            c
        }
    };
    let deps =
        tx.cell_deps_iter()
            .map(|dep| {
                if dep.out_point() == *point { dep.as_builder().out_point(packed::OutPoint::default()).build() } else { dep }
            })
            .collect();
    let normalized =
        tx.as_advanced_builder().set_outputs(tx.outputs().into_iter().map(neutral).collect()).set_cell_deps(deps).build();
    let mut digests = vec![sha(normalized.data().as_slice())];
    for pt in tx.input_pts_iter() {
        let (input, data) = ctx.get_cell(&pt).unwrap();
        digests.push(sha(neutral(input).as_slice()));
        digests.push(sha(&data));
    }
    for dep in tx.cell_deps_iter().filter(|d| d.out_point() != *point) {
        let (cell, data) = ctx.get_cell(&dep.out_point()).unwrap();
        digests.push(sha(cell.as_slice()));
        digests.push(sha(&data));
    }
    sha(digests.concat().as_bytes())
}

const REL: u64 = 1 << 63;
const WAIT: u64 = 5760;
const AMOUNT: u64 = 300 * UNIT;
const DEV: &str = "7b8cd34cd5e3374aa9dfac108cf12336e931933e892f54471e469fc1b31a3cca";
const LOCAL: &str = "90857433dc50162c8b0ed2112173fd078dabfd19ab8dd61802e30e3b42fb369a";

fn bytes(k: &str) -> Vec<u8> {
    let profile: Value = serde_json::from_str(include_str!("../docs/profiles.json")).unwrap();
    hex::decode(&profile[k].as_str().unwrap()[2..]).unwrap()
}
fn typed(id: packed::Byte32, args: &[u8]) -> packed::Script {
    packed::Script::new_builder()
        .code_hash(id)
        .hash_type(ScriptHashType::Type)
        .args(Bytes::copy_from_slice(args).pack())
        .build()
}
// Match upstream test-only contract identities. Optional peers have inert code.
// The measured Script always contains the actual pinned implementation.
fn marker(name: &str) -> packed::Script {
    let mut arg = [0; 32];
    arg[32 - name.len()..].copy_from_slice(name.as_bytes());
    typed(ckb_testtool::ckb_chain_spec::consensus::TYPE_ID_CODE_HASH.pack(), &arg)
}
fn cases(dev: bool) -> Vec<(&'static str, i8)> {
    let mut cases = vec![
        ("apply", 0),
        ("apply-short", 7),
        ("apply-long", 7),
        ("apply-empty", 7),
        ("apply-oversized", 7),
        ("apply-misplaced", 6),
        ("apply-duplicate", 6),
        ("apply-position-before-data", 6),
        ("apply-no-main", 12),
        ("apply-disabled", -1),
        ("apply-other-args", 0),
        ("apply-other-config", 12),
        ("apply-opaque", 0),
        ("refund", 0),
        ("refund-split", 0),
        ("refund-extra", 0),
        ("refund-under", 64),
        ("refund-over", 0),
        ("refund-redirect", 64),
        ("refund-batched", 0),
        ("refund-second-since", 63),
        ("refund-mixed-lock", 62),
        ("refund-wrong-lock-and-since", 62),
        ("refund-recreate", 6),
        ("refund-missing-schedule", 12),
        ("refund-short-schedule", 12),
        ("refund-changed-schedule", 0),
        ("refund-other-args", 0),
        ("refund-absolute", 63),
        ("refund-epoch", 63),
        ("refund-earlier", 63),
        ("refund-later", 63),
        ("refund-since-before-amount", 63),
        ("refund-no-main", 12),
        ("refund-disabled", -1),
        ("refund-das-untagged", 0),
        ("refund-das-untyped", -80),
        ("refund-das-balance", 0),
        ("refund-das-balance-args", -80),
        ("refund-das-account", 0),
        ("refund-das-sale", 0),
        ("refund-das-offer", 0),
        ("refund-das-reverse", 0),
        ("refund-das-dpoint", 0),
        ("refund-das-unrelated", -80),
    ];
    if dev {
        cases.extend([("pre-peer", 0), ("pre-missing", 6), ("apply-wrong-action", 6), ("refund-wrong-action", 6)]);
    }
    cases
}
fn execute(name: &str, dev: bool, elf: &Bytes, reference: bool, expected: i8) -> (Value, Value) {
    let mut ctx = Context::new_with_deterministic_rng();
    let always = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let owner = ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::from(vec![1])).unwrap();
    let other = ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::from(vec![2])).unwrap();
    let point = ctx.deploy_cell(elf.clone());
    let args = if name.ends_with("other-args") { vec![0x42; 33] } else { vec![] };
    let selected = ctx.build_script_with_hash_type(&point, ScriptHashType::Data2, Bytes::from(args)).unwrap();
    let mut b = TransactionBuilder::default();
    let mut main = bytes("main");
    let mut schedule = bytes("schedule");
    if name.ends_with("disabled") {
        main[109] = 0;
    }
    if name == "refund-short-schedule" {
        schedule.pop();
    }
    let wait = if name == "refund-changed-schedule" { 12 } else { WAIT };
    if wait != WAIT {
        schedule[17..21].copy_from_slice(&(wait as u32).to_le_bytes());
    }
    let id = if dev ^ (name == "apply-other-config") { DEV } else { LOCAL };
    for (kind, data) in [(104u32, main), (101, schedule)] {
        if (kind == 104 && name.ends_with("no-main")) || (kind == 101 && name == "refund-missing-schedule") {
            continue;
        }
        let role = typed(packed::Byte32::from_slice(&hex::decode(id).unwrap()).unwrap(), &kind.to_le_bytes());
        let pt = packed::OutPoint::new([0x11; 32].pack(), kind);
        ctx.create_cell_with_out_point(pt.clone(), cell(&other, Some(role), 2000 * UNIT), Bytes::from(data));
        b = b.cell_dep(packed::CellDep::new_builder().out_point(pt).build());
    }
    let apply = name.starts_with("apply");
    let pre = name.starts_with("pre");
    let mut action = if apply {
        "apply"
    } else if pre {
        "pre"
    } else {
        "refund"
    };
    if name.ends_with("wrong-action") {
        action = if apply { "refund" } else { "apply" };
    }
    let count = if apply {
        0
    } else if matches!(name, "refund-batched" | "refund-second-since" | "refund-mixed-lock" | "refund-wrong-lock-and-since")
    {
        2
    } else {
        1
    };
    // Independent fee input makes the first group input nonzero.
    for index in 0..=count {
        let fee = index == 0;
        let same = !fee && !(index == 2 && matches!(name, "refund-mixed-lock" | "refund-wrong-lock-and-since"));
        let mut since = match name {
            "refund-absolute" => wait,
            "refund-epoch" => REL | (1 << 61) | wait,
            "refund-earlier" | "refund-since-before-amount" => REL | (wait - 1),
            "refund-later" => REL | (wait + 1),
            "refund-second-since" | "refund-wrong-lock-and-since" if index == 2 => 0,
            _ => REL | wait,
        };
        if fee {
            since = 0;
        }
        let p = packed::OutPoint::new([0x22; 32].pack(), index);
        let output = cell(
            if same { &owner } else { &other },
            (!fee).then(|| selected.clone()),
            if fee { 10_000 * UNIT } else { AMOUNT },
        );
        let data = if fee { Bytes::new() } else { Bytes::from(vec![0x59; 32]) };
        ctx.create_cell_with_out_point(p.clone(), output, data);
        b = b.input(packed::CellInput::new_builder().previous_output(p).since(since).build());
        let opaque = if name == "apply-opaque" { Bytes::from(vec![0xbb; 4097]) } else { Bytes::new() };
        b = b.witness(opaque.pack());
    }
    if (reference || dev) && name != "apply-action-missing" {
        let mut record = bytes(action);
        match name {
            "apply-action-duplicate" => b = b.witness(Bytes::copy_from_slice(&record).pack()),
            "apply-action-truncated" => record.truncate(24),
            "apply-action-tag" => record[3] = 1,
            "apply-action-offset" => record[15] = 0,
            "apply-action-spelling" => record[36] = 0,
            "apply-action-params" => record[37] = 1,
            _ => {}
        }
        b = b.witness(Bytes::from(record).pack());
    }
    let mut outputs = vec![];
    if apply {
        let len = match name {
            "apply-short" | "apply-position-before-data" => 31,
            "apply-long" => 33,
            "apply-empty" => 0,
            "apply-oversized" => 4097,
            _ => 32,
        };
        if matches!(name, "apply-misplaced" | "apply-position-before-data") {
            outputs.push((cell(&other, None, AMOUNT), Bytes::new()));
        }
        for _ in 0..if name == "apply-duplicate" { 2 } else { 1 } {
            outputs.push((
                cell(&owner, Some(selected.clone()), if len > 1000 { 5000 * UNIT } else { AMOUNT }),
                Bytes::from(vec![0x59; len]),
            ));
        }
    } else {
        let mut returned = count as u64 * AMOUNT - UNIT;
        match name {
            "refund-under" | "refund-since-before-amount" => returned -= 1,
            "refund-over" => returned += 1,
            "refund-extra" => returned += 2 * UNIT,
            _ => {}
        }
        if name == "refund-split" {
            outputs.push((cell(&owner, None, 120 * UNIT), Bytes::new()));
            returned -= 120 * UNIT;
        }
        outputs.push((
            cell(
                if name == "refund-redirect" { &other } else { &owner },
                (name == "refund-recreate").then(|| selected.clone()),
                returned,
            ),
            Bytes::new(),
        ));
        if name.starts_with("refund-das") || name == "pre-peer" {
            let mut owner_args = [0; 42];
            owner_args[0] = if name == "refund-das-untagged" { 3 } else { 5 };
            let lock = if pre { other.clone() } else { typed(marker("fake-das-lock").calc_script_hash(), &owner_args) };
            let peer = match name {
                "pre-peer" => Some("pre-account-cell-type"),
                "refund-das-balance" | "refund-das-balance-args" => Some("balance-cell-type"),
                "refund-das-account" => Some("account-cell-type"),
                "refund-das-sale" => Some("account-sale-cell-type"),
                "refund-das-offer" => Some("offer-cell-type"),
                "refund-das-reverse" => Some("reverse-record-cell-type"),
                "refund-das-dpoint" => Some("dpoint-cell-type"),
                "refund-das-unrelated" => Some("unrelated"),
                _ => None,
            };
            let ty = peer.map(|n| {
                let code = marker(n);
                let p = packed::OutPoint::new([0x33; 32].pack(), 1);
                ctx.create_cell_with_out_point(p, cell(&other, Some(code.clone()), 1000 * UNIT), ALWAYS_SUCCESS.clone());
                typed(code.calc_script_hash(), if name == "refund-das-balance" { &[] } else { &[1, 2] })
            });
            outputs.push((cell(&lock, ty, AMOUNT), Bytes::new()));
        }
    }
    for (out, data) in outputs {
        b = b.output(out).output_data(data.pack());
    }
    let tx = ctx.complete_tx(b.build());
    let normalized =
        tx.as_advanced_builder().set_witnesses(tx.witnesses().into_iter().take(count as usize + 1).collect()).build();
    let digest = fixture_hash(&ctx, if dev { &tx } else { &normalized }, &selected, &point);
    let whole = ctx.verify_tx(&tx, MAX_CYCLES);
    let trace = cost_trace::measure(&ctx, &tx, &selected, ScriptGroupType::Type, MAX_CYCLES);
    assert_eq!(trace.status, "measured", "{:?} {whole:?}", trace.unavailable_reason);
    let [vm] = trace.vms.as_slice() else { panic!("one VM") };
    assert_eq!(vm.program_sha256, sha(elf));
    assert_eq!(vm.vm_version, 2);
    assert_eq!(trace.authoritative_cycles, trace.stepped_cycles);
    let exit = trace.exit_code.unwrap();
    assert_eq!(exit, expected, "{name} reference={reference} dev={dev} {whole:?}");
    assert_eq!(whole.is_ok(), exit == 0, "{whole:?}");
    let fixture = json!({"intent_sha256":digest,"operation":action});
    let group = json!({"exit":exit,"group_cycles":trace.authoritative_cycles.unwrap(),"transaction_cycles":whole.ok(),
        "stack_bytes":vm.observed_stack_bytes,"touched_bytes":vm.touched_guest_page_bytes,
        "tx_bytes":tx.data().as_slice().len(),"script_hash":hex::encode(selected.calc_script_hash().as_slice())});
    (fixture, group)
}
fn facts(elf: &Bytes) -> Value {
    json!({"vm_version":2,"hash_type":"data2","elf_bytes":elf.len(),"elf_sha256":sha(elf),
        "code_hash":hex::encode(packed::CellOutput::calc_data_hash(elf).as_slice()),
        "code_cell_shannons":(elf.len() as u64+61)*UNIT})
}
#[test]
fn paired_execution() {
    let mut report = json!({});
    for (entry, prefix) in [("interoperable", ""), ("verify", "live-")] {
        let dev = entry == "interoperable";
        let rust: Bytes = fs::read(format!("target/reference/{prefix}apply-register-cell-type")).unwrap().into();
        let native: Bytes = fs::read(format!("target/artifacts/{entry}.elf")).unwrap().into();
        let mut rows = vec![];
        let mut seen = BTreeSet::new();
        for (case, expected) in cases(dev) {
            eprintln!("{entry}/{case}");
            let (intent, upstream) = execute(case, dev, &rust, true, expected);
            let (second, cellscript) = execute(case, dev, &native, false, expected);
            assert_eq!(intent, second);
            assert!(seen.insert(intent["intent_sha256"].as_str().unwrap().to_owned()));
            rows.push(json!({"case":case,"intent":intent,"rust":upstream,"cellscript":cellscript}));
        }
        report[entry] = json!({"rust":facts(&rust),"cellscript":facts(&native),"rows":rows});
    }
    let snapshot = serde_json::to_string_pretty(&report).unwrap() + "\n";
    fs::write("target/results.json", &snapshot).unwrap();
    assert_eq!(sha(snapshot.as_bytes()), sha(&fs::read("docs/results.json").unwrap()));
}

// Selective pass and source controls. Exact deployment identity is expected
// to change, so only normalized intents and measured behavior are compared.
#[test]
fn controls() {
    use camino::Utf8Path;
    use cellscript::{CompilerDiagnostics, OptimizationPass};
    let public: Value = serde_json::from_str(include_str!("../docs/results.json")).unwrap();
    let mut results = json!({});
    let source = include_str!("../src/app.cell");
    let start = source.find("    if op == PRE_REGISTER").unwrap();
    let end = source.rfind("    return validate(op,").unwrap();
    let branch = &source[start..end];
    let shared = source.replacen(branch, "", 1).replacen("    return 27;", &format!("{branch}    return 27;"), 1);
    for (name, src, flags) in [
        ("inlining-off", source, CompilerDiagnostics::default().without(OptimizationPass::Inlining)),
        ("shared-pre-registration", shared.as_str(), CompilerDiagnostics::default()),
    ] {
        let dir = Utf8Path::new("target/controls").join(name);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.cell");
        fs::write(dir.join("Cell.toml"), include_str!("../Cell.toml").replace("src/routes.cell", "app.cell")).unwrap();
        fs::write(&path, src).unwrap();
        let meta = cellscript_did_contracts::compile(path.as_str(), &dir, "verify", flags);
        let elf: Bytes = fs::read(dir.join("verify.elf")).unwrap().into();
        let mut rows = vec![];
        for (i, (case, expected)) in cases(false).into_iter().enumerate() {
            let (intent, group) = execute(case, false, &elf, false, expected);
            assert_eq!(intent, public["verify"]["rows"][i]["intent"]);
            rows.push(json!({"case":case,"exit":group["exit"],"cycles":group["group_cycles"],"stack":group["stack_bytes"],"pages_bytes":group["touched_bytes"]}));
        }
        results[name] = json!({"compiler":meta,"rows":rows});
    }
    fs::write("target/controls.json", format!("{results:#}\n")).unwrap();
    assert_eq!(results, serde_json::from_slice::<Value>(&fs::read("docs/controls.json").unwrap()).unwrap());
}

#[test]
#[ignore = "requires the generated admission ELF, run research/admission/replay.sh"]
fn admission_vm() {
    let public: Value = serde_json::from_str(include_str!("../docs/results.json")).unwrap();
    let elf: Bytes = fs::read("target/admission-review/verify.elf").unwrap().into();
    let mut rows = vec![];
    for (i, (case, expected)) in cases(false).into_iter().enumerate() {
        let (intent, group) = execute(case, false, &elf, false, expected);
        assert_eq!(intent, public["verify"]["rows"][i]["intent"]);
        assert_eq!(group, public["verify"]["rows"][i]["cellscript"]);
        rows.push(json!({"case":case,"cellscript":group}));
    }
    assert_eq!(facts(&elf), public["verify"]["cellscript"]);
    let data = json!({"rows":rows,"artifact":facts(&elf)});
    fs::write("target/admission-review/results.json", format!("{data:#}\n")).unwrap();
    assert_eq!(data, serde_json::from_slice::<Value>(&fs::read("research/admission/results.json").unwrap()).unwrap());
}

// Explicit scope of the optional canonical decoder, outside the paired set.
#[test]
fn reject_unrecognized_action_records() {
    let elf: Bytes = fs::read("target/artifacts/interoperable.elf").unwrap().into();
    for field in ["missing", "duplicate", "truncated", "tag", "offset", "spelling", "params"] {
        execute(&format!("apply-action-{field}"), true, &elf, false, 46);
    }
}
