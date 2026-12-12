// SPDX-License-Identifier: MIT
use cellscript::ckb_blake2b256 as hash;
use ckb_testtool::{
    ckb_chain_spec::ChainSpec,
    ckb_types::{bytes::Bytes, core::ScriptHashType, packed, prelude::*},
};
use secp256k1::{Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::fs;
fn esc(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\x{b:02x}")).collect()
}
fn script(id: &str, role: ScriptHashType, args: &[u8]) -> packed::Script {
    let bytes: [u8; 32] = hex::decode(id).unwrap().try_into().unwrap();
    packed::Script::new_builder().code_hash(bytes.pack()).hash_type(role).args(Bytes::copy_from_slice(args).pack()).build()
}
fn main() {
    // The first spendable miner output on the fixed integration chain.
    let first = packed::CellInput::new_builder()
        .previous_output(
            packed::OutPoint::new_builder()
                .tx_hash(
                    packed::Byte32::from_slice(
                        &hex::decode("f2851a07cb2e20e98d2d44bd9e779591be1210c06bf89855d0d95491172897a6").unwrap(),
                    )
                    .unwrap(),
                )
                .build(),
        )
        .build();
    let args = hash(&[first.as_slice(), &0u64.to_le_bytes()].concat());
    let config = packed::Script::new_builder()
        .code_hash(ckb_testtool::ckb_chain_spec::consensus::TYPE_ID_CODE_HASH)
        .hash_type(ScriptHashType::Type)
        .args(Bytes::copy_from_slice(&args).pack())
        .build();
    let key = SecretKey::from_byte_array(&[0x37; 32]).unwrap();
    let admin = hex::encode(&hash(&key.public_key(&Secp256k1::new()).serialize())[..20]);
    let path = fs::canonicalize(".deps/ckb/test/template/specs/integration.toml").unwrap();
    let resource = serde_json::from_value(json!({"file":path})).unwrap();
    let genesis = ChainSpec::load_from(&resource).unwrap().build_genesis().unwrap();
    let tx = genesis.transactions()[0].clone();
    let out = tx.outputs().get(1).unwrap();
    let sighash = hex::encode(out.type_().to_opt().unwrap().calc_script_hash().as_slice());
    let local = hex::encode(config.calc_script_hash().as_slice());
    println!("CONFIG_CELL_TYPE_ID=0x{local}\nSUPER_CODE_HASH=0x{sighash}\nSUPER_ARGS=0x{admin}");
    let template: Value = serde_json::from_slice(&fs::read("docs/profiles.json").unwrap()).unwrap();
    let main = hex::decode(&template["main"].as_str().unwrap()[2..]).unwrap();
    let src = include_str!("../src/app.cell");
    assert!(src.contains(&esc(&hash(&main))));
    println!("main hash {}", esc(&hash(&main)));
    for id in [local.as_str(), "7b8cd34cd5e3374aa9dfac108cf12336e931933e892f54471e469fc1b31a3cca"] {
        for role in [104u32, 101] {
            let digest = script(id, ScriptHashType::Type, &role.to_le_bytes()).calc_script_hash();
            assert!(src.contains(&esc(digest.as_slice())));
            println!(
                "{id} {role} {}",
                esc(script(id, ScriptHashType::Type, &role.to_le_bytes()).calc_script_hash().as_slice())
            );
        }
    }
}
