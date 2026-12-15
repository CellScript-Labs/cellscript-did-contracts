// SPDX-License-Identifier: MIT
// Apply only to a disposable upstream.rev source archive. No test expectations
// change. Stabilize price order for same-input measurements. A native deployment can add a pinned CellDep.
import fs from 'node:fs'

const file = 'tests/src/util/template_parser.rs'
let src = fs.readFileSync(file, 'utf8')
function replace(needle, body) {
  if (src.split(needle).length !== 2) throw Error(needle)
  src = src.replace(needle, body)
}
src = src.replace('mock_cell_deps: Vec<MockCellDep>,', 'mock_cell_deps: Vec<MockCellDep>,\n    original_deps: usize, fixture_indices: Vec<usize>,')
  .replaceAll('mock_cell_deps: vec![],', 'mock_cell_deps: vec![],\n            original_deps: 0, fixture_indices: Vec::new(),')
replace('let mut mocked_cell_deps = vec![];', `
        let mut mocked_cell_deps = vec![];
        self.fixture_indices = cell_deps.iter().enumerate().filter_map(|(i, item)| {
            if item["tmp_type"].as_str() == Some("full") { Some(i) } else { None }
        }).collect();
        let mut extensions = Vec::new();
        if env::var(BINARY_VERSION).as_deref() == Ok("debug") {
            for item in &cell_deps {
                if item["tmp_type"].as_str() != Some("contract") { continue; }
                if let Some(name) = item["tmp_file_name"].as_str() {
                    let extra = format!("{}-engine", name.trim_end_matches("-cell-type"));
                    if PathBuf::from("../build/debug").join(&extra).is_file() && !extensions.contains(&extra) {
                        extensions.push(extra);
                    }
                }
            }
        }`)
replace('self.tx_builder.set(builder.set_cell_deps(mocked_cell_deps));', `
        self.original_deps = mocked_cell_deps.len();
        for name in &extensions {
            let (_, _, cell_dep, output, data) =
                self.mock_contract(name, false, false, Some(mocked_cell_deps.len()));
            self.mock_cell_deps.push(MockCellDep {
                cell_dep: cell_dep.clone(), output, data, header: None,
            });
            mocked_cell_deps.push(cell_dep);
        }
        self.tx_builder.set(builder.set_cell_deps(mocked_cell_deps));`)
replace('match verifier.verify(self.max_cycles) {', `
        let result = verifier.verify(self.max_cycles);
        let raw = tx.data().raw().as_builder()
            .cell_deps(tx.cell_deps().into_iter().take(self.original_deps).collect::<Vec<_>>().pack()).build();
        let normalized = tx.data().as_builder().raw(raw).build();
        let mut hasher = ckb_hash::new_blake2b();
        hasher.update(normalized.as_slice());
        for input in &mock_tx.mock_info.inputs {
            hasher.update(input.output.as_slice());
            hasher.update(&(input.data.len() as u64).to_le_bytes());
            hasher.update(input.data.as_ref());
        }
        for &index in &self.fixture_indices {
            let dep = &mock_tx.mock_info.cell_deps[index];
            hasher.update(&(index as u64).to_le_bytes());
            hasher.update(dep.output.as_slice());
            hasher.update(&(dep.data.len() as u64).to_le_bytes());
            hasher.update(dep.data.as_ref());
        }
        let mut digest = [0u8; 32];
        hasher.finalize(&mut digest);
        let witnesses = tx.data().witnesses();
        let payload: usize = witnesses.into_iter().map(|w| w.raw_data().len()).sum();
        println!("PROFILE\\t{}\\t{}\\t{}\\t{}\\t{}\\t{}\\t{}",
            std::thread::current().name().unwrap_or(""), hex::encode(&digest),
            tx.data().as_slice().len(), tx.data().witnesses().as_slice().len(), payload,
            tx.cell_deps().len(), match &result {
                Ok(cycles) => format!("ok {}", cycles),
                Err(err) => err.to_string()
            });
        match result {`)
fs.writeFileSync(file, src)

// Rust HashMap iteration would otherwise vary ConfigCellPrice wire bytes
// between processes. Keep every row and sort its existing numeric key.
const generator = 'tests/src/util/template_generator.rs'
src = fs.readFileSync(generator, 'utf8')
replace('for (_, price) in self.prices.iter() {', `let mut sorted = self.prices.iter().collect::<Vec<_>>();
        sorted.sort_by_key(|(k, _)| **k);
        for (_, price) in sorted {`)
fs.writeFileSync(generator, src)
