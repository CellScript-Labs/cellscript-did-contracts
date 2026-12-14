// SPDX-License-Identifier: MIT
//! Rebuild signed DID registration transactions with Recipe and both ProtocolBundle checkers.
//! Based on the MIT iCKB admission study, see NOTICE.md.
use cellscript::{
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

// Bind the package and genesis from the archived lock, independently of transaction data.
fn stage(path: &Path) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::copy("src/app.cell", path.join("src/main.cell")).unwrap();
    for file in ["Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("research/admission/package").join(file), path.join(file)).unwrap();
    }
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}

fn main() {
    let build_only = std::env::args().nth(1).as_deref() == Some("--build");
    let work = Path::new("target/admission-review");
    let name = "verify";
    let entry = name;
    let pkg = work.join(name);
    stage(&pkg);
    let path = pkg.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let select = EntrySelection::Action(entry.into());
    let module = compile_ordinary_module(root, "dev", Default::default(), select.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), select).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    assert_eq!(module.artifact(), elf);
    let (chain, genesis) = module.deployment_network();
    let network = json!({"chain_id":chain,"genesis_hash":genesis});
    let meta = module.metadata();
    let strict = cellscript::proof_plan::soundness::check_metadata(meta, true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    assert!(meta.runtime.proof_plan.iter().all(|p| p.status == "ckb-runtime" && p.on_chain_checked));
    let public = fs::read("target/artifacts/verify.elf").unwrap();
    assert_eq!(public.as_slice(), elf);
    eprintln!("public={} candidate={} identical={}", public.len(), elf.len(), elf == public);
    assert_eq!(meta.target_profile.minimum_vm_version, 2);
    assert_eq!(meta.target_profile.deployment_hash_types, ["data2"]);
    let effects = &meta.actions.iter().find(|a| a.name == entry).unwrap().effects;
    let compiled = json!({"verify":{"public_sha256":sha(&public),"elf_sha256":sha(elf),"elf_bytes":elf.len(),"same_elf":elf==public,
        "proof_records":meta.runtime.proof_plan.len(),"strict_issues":strict.issue_count,"effects":effects}});
    write(&work.join("compiled.json"), &compiled);
    fs::write(work.join("verify.elf"), elf).unwrap();
    if build_only {
        return;
    }
    fs::write(work.join(format!("{name}.json")), metadata).unwrap();
    fs::write(work.join(format!("{name}.record")), record).unwrap();
    fs::write(work.join(format!("{name}.map")), map).unwrap();
    write(&work.join(format!("{name}.ordinary.json")), &serde_json::to_value(meta).unwrap());
    let mut pair = vec![];
    for (mode, file) in [("developer", format!("{name}.ordinary.json")), ("architect", format!("{name}.json"))] {
        let sdk = format!("{name}-{mode}-sdk");
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(work)
            .args(["gen-builder", "--metadata", &file, "--target", "typescript", "--output", &sdk])
            .status()
            .unwrap();
        assert!(status.success());
        let mut d = json!({"id":entry,"package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
                "entry":{"kind":"action","name":entry},"script_role":"type",
                "files":{"artifact":format!("{name}.elf"),"metadata":file,"builder_manifest":format!("{sdk}/cellscript-builder-manifest.json")},
                "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":null,
                "code_cell_dep":{"out_point":{"tx_hash":null,"index":2},"dep_type":"code"}}});
        if mode == "developer" {
            d["compiled_source"] = json!({"package":name,"environment":"dev"});
        } else {
            d["files"]["lowering_record"] = json!(format!("{name}.record"));
            d["files"]["source_map"] = json!(format!("{name}.map"));
        }
        pair.push(d);
    }

    review(work, network, pair);
}
fn review(work: &Path, network: Value, items: Vec<Value>) {
    let raw = fs::read("docs/signed.json").unwrap();
    let archive: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(network, archive["network"]);
    let saved = &archive["run"];
    let deploy = &saved["deployment"];
    let mut restored = deploy["tx"].clone();
    for (index, path) in [
        "target/reference/live-config-cell-type",
        "target/reference/live-apply-register-cell-type",
        "target/admission-review/verify.elf",
    ]
    .into_iter()
    .enumerate()
    {
        let bin = fs::read(path).unwrap();
        assert_eq!(restored["outputs_data"][index], json!({"sha256":sha(&bin)}));
        restored["outputs_data"][index] = json!(bytes(&bin));
    }
    assert_eq!(deploy["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    assert_eq!(deploy["status"]["status"], "committed");
    let mut steps = vec![];
    let mut previous = deploy;
    for (i, phase) in ["apply", "refund"].into_iter().enumerate() {
        let receipt = &saved["trials"]["native"]["stages"][i];
        let slot = if i == 0 { 5 } else { 0 };
        let tx = &receipt["tx"];
        let mut resolved = cell(&previous["tx"], slot);
        let input = &tx["inputs"][0];
        let prev = point(&input["previous_output"]);
        assert_eq!(prev, json!({"tx_hash":previous["tx_hash"],"index":slot}));
        resolved["out_point"] = prev;
        resolved["since"] = json!(number(&input["since"]));
        steps.push(check(work, &network, &items, receipt, &deploy["tx_hash"], resolved, phase));
        previous = receipt;
    }
    let compiled: Value = serde_json::from_slice(&fs::read(work.join("compiled.json")).unwrap()).unwrap();
    let result = json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "public_compiler":fs::read_to_string("compiler.rev").unwrap().trim(),"signed_sha256":sha(&raw),
        "source_sha256":sha(&fs::read("src/app.cell").unwrap()),
        "deployment":deploy["tx_hash"],"artifacts":compiled,"network":network,"steps":steps});
    write(&work.join("evidence.json"), &result);
}

fn check(
    work: &Path,
    network: &Value,
    items: &[Value],
    receipt: &Value,
    deployment: &Value,
    resolved: Value,
    phase: &str,
) -> Value {
    assert_eq!(receipt["status"]["status"], "committed");
    let tx = &receipt["tx"];
    let original = unpack(tx);
    assert_eq!(receipt["tx_hash"], bytes(original.calc_tx_hash().as_slice()));
    assert_eq!(original.raw().inputs().len(), 1);
    assert_eq!(original.raw().outputs().len(), 1);
    let output = cell(tx, 0);
    let mut recipe =
        json!({"roots":["transition"],"actions":{"transition":{"inputs":["in0"],"outputs":["out0"],"children":[]}}});
    let mut descriptors = [vec![], vec![]];
    let mut roles = vec![];
    let mut expected = vec![];
    let mut dep_claims = vec![];
    let deps: Vec<_> = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect();

    let (location, port, selected) =
        if phase == "apply" { ("output", "out0", &output) } else { ("input", "in0", &resolved) };
    let script = &selected["type"];
    let id = "verify";
    let role = "type";
    assert_eq!(script["hash_type"], "data2");
    assert_eq!(script["code_hash"], format!("0x{}", items[0]["deployment"]["artifact_hash"].as_str().unwrap()));
    roles.push(json!({"artifact":id,"name":port,"location":location,"index":0,"ownership":"shared-read",
        "expected_lock":selected["lock"],"expected_type":selected["type"],"cell_commitment":selected["cell_commitment"],"exact_capacity":selected["capacity"]}));
    expected.push((script_hash(script), role));
    for (side, set) in descriptors.iter_mut().enumerate() {
        let mut item = items[side].clone();
        item["deployment"]["script"] = script.clone();
        item["deployment"]["code_cell_dep"]["out_point"]["tx_hash"] = deployment.clone();
        assert!(deps.contains(&item["deployment"]["code_cell_dep"]));
        set.push(item);
    }
    recipe["actions"]["transition"]["children"] = json!([id]);
    recipe["actions"][id] = json!({"entry":{"entry":items[0]["entry"],"slot_action":"transition","location":location,"port":port,"script_role":role,"script":script}});
    for (di, d) in deps.iter().enumerate() {
        dep_claims.push(json!({"artifact":id,"name":format!("dependency-{di}"),"index":di,"cell_dep":d}));
    }
    let parse = |recipe: Value| serde_json::from_value::<Recipe>(recipe).unwrap().plan().unwrap();
    let plan = parse(recipe.clone());
    let inputs = plan.bind_inputs([(RecipeRole::new("transition", "in0"), resolved)].into()).unwrap();
    let outputs = plan.bind_outputs([(RecipeRole::new("transition", "out0"), output)].into()).unwrap();
    assert_eq!(original.witnesses().len(), 1);
    let raw = original.witnesses().get(0).unwrap().raw_data();
    let parsed = packed::WitnessArgs::from_slice(&raw).unwrap();
    assert!(parsed.input_type().is_none());
    let lock = parsed.lock().to_opt().unwrap().raw_data();

    assert!(parsed.output_type().is_none());
    let slots = json!([{"lock":hash(&lock),"lock_bytes":bytes(&lock)}]);
    let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
            "header_deps":tx["header_deps"],"witnesses":slots,"fee_policy_hash":hash(b"exact-100000000"),
            "change_policy_hash":hash(b"exact-outputs")},
        "roles":roles,"header_deps":[],"cell_deps":dep_claims,"witnesses":[]});
    let mut result = json!({"trial":"native","operation":phase,"node_status":receipt["status"]["status"],
        "tx_hash":receipt["tx_hash"],"signed_sha256":sha(original.as_slice()),"bytes":original.as_slice().len(),
        "recipe":recipe,"witness_bytes":raw.len(),"native_groups":expected.len()});
    let mut reports = vec![];
    for (assurance, set) in ["developer", "architect"].into_iter().zip(descriptors) {
        input["artifacts"] = json!(set);
        let path = work.join(format!("{phase}-{assurance}.json"));
        write(&path, &input);
        let validate = |p: &Path| {
            if assurance == "developer" { check_compiled_protocol_bundle_file(p) } else { check_protocol_bundle_file(p) }
        };
        let verdict = validate(&path);

        let probe = work.join("external.json");
        let mut external = input.clone();
        external["artifacts"] = json!([]);
        external["roles"] = json!([]);
        external["cell_deps"] = json!([]);
        write(&probe, &external);
        assert!(validate(&probe).unwrap_err().message.contains("ProtocolBundle must contain between 1 and"));
        let report = verdict.unwrap();
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        for item in &set {
            let name = item["id"].as_str().unwrap();
            assert_eq!(report.evidence.metadata_transaction_validation[name].status, "ok");
        }
        {
            let probe = work.join("changed.json");
            {
                let field = "lock_bytes";
                let mut changed = input.clone();
                let mut signature = decode(&slots[0][field]);
                signature[0] ^= 1;
                changed["transaction"]["witnesses"][0][field] = json!(bytes(&signature));
                write(&probe, &changed);
                let error = validate(&probe).unwrap_err();
                assert!(error.message.contains(&format!("witness[0].{field} does not match")), "{error:?}");
            }
            let mut changed = input.clone();
            changed["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
            write(&probe, &changed);
            assert!(validate(&probe).unwrap().conflicts.iter().any(|c| c.code == "PB203"));
        }
        reports.push(report);
    }
    let [developer, architect] = reports.as_slice() else { unreachable!() };
    plan.check_compiled_projection(&developer.bundle).unwrap();
    plan.check_bundle(&architect.bundle).unwrap();
    let mut wrong = recipe.clone();
    let id = recipe["actions"]["transition"]["children"][0].as_str().unwrap();
    wrong["actions"][id]["entry"]["script"]["args"] = json!("0x00");
    let misplaced = parse(wrong);
    assert!(misplaced.check_compiled_projection(&developer.bundle).is_err());
    assert!(misplaced.check_bundle(&architect.bundle).is_err());
    let dev = serde_json::to_vec(&developer).unwrap();
    let arch = serde_json::to_vec(&architect).unwrap();
    assert_ne!(developer.bundle_hash, architect.bundle_hash);
    assert!(materialize_protocol_bundle_report(&dev).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&dev, &architect.bundle_hash).is_err());
    let (a, da) = materialize_compiled_protocol_bundle_report(&dev, &developer.bundle_hash).unwrap();
    let (b, db) = materialize_protocol_bundle_report(&arch).unwrap();
    assert_eq!(da.script_groups, db.script_groups);
    assert_eq!(da.script_groups.len(), expected.len());
    assert_eq!(da.artifact_assurance, "compiled-source");
    assert_eq!(db.artifact_assurance, "independent");
    for (assurance, tx, ev) in [("developer", a, da), ("architect", b, db)] {
        assert_eq!(tx.data().as_slice(), original.as_slice());
        assert_eq!(ev.raw_transaction_hash, receipt["tx_hash"]);
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, 100_000_000);
        for (script, role) in &expected {
            let group = ev.script_groups.iter().find(|g| g.script_hash == *script && g.script_role == *role).unwrap();
            let idx = |present| if present { vec![0u32] } else { vec![] };
            assert_eq!(group.input_indexes.iter().map(|c| c.global_index).collect::<Vec<_>>(), idx(phase == "refund"));
            assert_eq!(group.output_indexes.iter().map(|c| c.global_index).collect::<Vec<_>>(), idx(phase == "apply"));
        }
        result[assurance] = json!({"admitted":true,"assurance":ev.artifact_assurance,"groups":ev.script_groups,"fee_shannons":ev.fee_shannons});
    }
    result["controls"] = json!({"wrong_recipe_script":true,"assurance_mixing":true,
        "stale_lock_commitment":true,"dep_order":true,"empty_artifacts":true});
    result
}
