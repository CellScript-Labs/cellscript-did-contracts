// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {createHash} from 'node:crypto'
import path from 'node:path'

const stage = process.argv[2]
const read = f => fs.readFileSync(f, 'utf8').trim()
const file = (version, name) => path.join(stage, 'source', 'build', version, name)
const logs = run => read(path.join(stage, 'logs', run + '.log'))
const compiler = read('compiler.rev')
const original = logs('upstream-release')
const failed = [
  'income_cell_type::income_consolidate::test_income_consolidate_migration',
  'sub_account_cell_type::config_sub_account::perf_has_expression',
  'witness_parser::witness_parser::parse_witness_cells',
  'witness_parser::witness_parser::parse_witness_end_with_unknown_witnesses',
  'witness_parser::witness_parser::parse_witness_error_cells_data_type',
  'witness_parser::witness_parser::parse_witness_error_cells_hash'
]
function checkSuite(text) {
  assert.match(text, /test result: FAILED\. 549 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out/)
  const names = text.split('\nfailures:\n').at(-1).split('\ntest result:')[0].trim().split(/\s+/)
  assert.deepEqual(names, failed)
}
checkSuite(original)

function parse(text) {
  checkSuite(text)
  const rows = []
  for (const line of text.split('\n')) {
    if (!line.includes('PROFILE\t')) continue
    const [name, digest, bytes, packed, payload, deps, outcome] = line.split('PROFILE\t')[1].split('\t')
    assert.match(digest, /^[0-9a-f]{64}$/)
    const ok = /^ok (\d+)$/.exec(outcome)
    const err = /source: ((?:Inputs|Outputs)\[\d+\]\.Type), .*error code (-?\d+) .*by-type-hash\/([0-9a-f]{64})\.html/.exec(outcome)
    assert(ok || err, outcome)
    const charge = {
      tx_bytes: Number(bytes), deps: Number(deps), cycles: ok ? Number(ok[1]) : null,
    }
    const intent = {
      name, digest, witness_vec_bytes: Number(packed), witness_payload_bytes: Number(payload),
      exit: ok ? 0 : Number(err[2]), failed_group: ok ? null : err[1],
      failed_type_id: ok ? null : err[3],
    }
    if (err) assert.notEqual(intent.exit, 0)
    rows.push({intent, charge})
  }
  assert.equal(rows.length, 543)
  return rows
}

const rust = parse(logs('paired-release'))
const native = parse(logs('paired-debug'))
const rows = rust.map(({intent, charge}, index) => {
  const other = native[index]
  assert.deepEqual(other.intent, intent)
  const extra = other.charge.deps - charge.deps
  assert(extra >= 0)
  assert.equal(other.charge.tx_bytes - charge.tx_bytes, 37 * extra)
  return {...intent, upstream: charge, translated: other.charge}
})

function artifact(file) {
  const bytes = fs.readFileSync(file)
  return {bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex')}
}

const programs = {}
for (const name of fs.readdirSync(path.join(stage, 'source/build/release')).sort()) {
  if (!name.endsWith('-cell-type')) continue
  const upstream = artifact(file('release', name))
  const translated = artifact(file('debug', name))
  const record = {upstream, translated, replaced: upstream.sha256 !== translated.sha256}
  if (record.replaced) {
    const key = name.slice(0, -'-cell-type'.length)
    const entry = key.replaceAll('-', '_')
    const elf = 'target/artifacts/' + entry + '.elf'
    assert.deepEqual(artifact(elf), translated)
    const meta = JSON.parse(read(elf + '.meta.json'))
    const plan = meta.runtime.proof_plan
    assert(plan.length > 0)
    for (const p of plan) {
      assert(p.on_chain_checked && p.codegen_coverage_status === 'covered', JSON.stringify(p))
      if (p.status === 'trusted-external') {
        assert.equal(p.evidence_tier, 'trusted-external')
        assert(p.coverage.includes('compiler-proves-external-internals:false'))
        assert(p.coverage.includes('trusted-external:' + key + '-engine:u8-args-v1=' + meta.runtime.trusted_external_verifiers[0].code_hash))
      } else {
        assert(['checked','ckb-runtime'].includes(p.status) && p.evidence_tier === 'checked-runtime')
      }
    }
    record.proof_records = plan.length
    record.lowering = artifact(elf + '.lowering.json')
    const engines = meta.runtime.trusted_external_verifiers ?? []
    if (engines.length) {
      assert.equal(engines.length, 1)
      const engine = engines[0]
      assert.equal(engine.scope, 'action:' + entry)
      record.engine = {...artifact(file('debug', engine.name)), data_hash: engine.code_hash}
    }
  }
  programs[name] = record
}
assert.equal(Object.keys(programs).length, 15)
const replaced = Object.values(programs).filter(p=>p.replaced).length
assert.equal(replaced, 15)

assert.deepEqual(Object.keys(programs).filter(name => programs[name].engine), [
  'account-cell-type', 'pre-account-cell-type', 'proposal-cell-type',
  'reverse-record-root-cell-type', 'sub-account-cell-type',
])

function summarize(values) {
  assert(values.length)
  return {sum: values.reduce((a,b)=>a+b,0), peak: Math.max(...values)}
}
const accepted = rows.filter(r=>r.exit === 0)
assert.equal(accepted.length,142)
function costs(arm) {
  return {
    accepted_tx_cycles: summarize(accepted.map(r=>r[arm].cycles)),
    tx_bytes: summarize(rows.map(r=>r[arm].tx_bytes)),
    accepted_tx_bytes: summarize(accepted.map(r=>r[arm].tx_bytes)),
    extra_deps: rows.reduce((sum,r)=>sum+(r[arm].deps-r.upstream.deps),0),
  }
}
const summary = {
  compiler, upstream: read('upstream.rev'), replaced, failures_in_both: failed,
  tests: 555, transactions: rows.length, accepted: accepted.length, rejected: rows.length - accepted.length,
  rust_costs: costs('upstream'), mixed_costs: costs('translated'),
  rust_elf_bytes: summarize(Object.values(programs).map(p=>p.upstream.bytes)),
  parent_elf_bytes: summarize(Object.values(programs).map(p=>p.translated.bytes)),
  verifier_elf_bytes: summarize(Object.values(programs).filter(p=>p.engine).map(p=>p.engine.bytes)),
  witness_vec_bytes: summarize(rows.map(r=>r.witness_vec_bytes)),
  witness_payload_bytes: summarize(rows.map(r=>r.witness_payload_bytes)),
  scope: 'Local upstream templates. The VM returns cycles for accepted transactions only. No production equivalence claim.',
}
console.log(JSON.stringify(summary))
fs.writeFileSync('target/suite.json', JSON.stringify({summary, programs, rows}, null, 2)+'\n')
