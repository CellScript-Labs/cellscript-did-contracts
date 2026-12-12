// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript_did_contracts::compile;
use serde_json::json;
use std::fs;
fn main() {
    let mut report = json!({});
    for entry in ["verify", "interoperable"] {
        report[entry] = compile("src/app.cell", Utf8Path::new("target/artifacts"), entry, Default::default());
    }
    fs::write("target/compiler.json", format!("{report:#}\n")).unwrap();
}
