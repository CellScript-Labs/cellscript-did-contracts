// SPDX-License-Identifier: MIT
#[test]
fn dump_profiles() {
    for action in ["apply_register", "refund_apply", "config", "pre_register"] {
        let fixture = common::init(action).as_json();
        let base = std::env::var("CAPTURE_DIR").unwrap();
        let path = std::path::Path::new(&base).join(format!("{action}.json"));
        std::fs::write(path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    }
}
