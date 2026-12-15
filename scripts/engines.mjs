// SPDX-License-Identifier: MIT
// Rebuild only the listed verifier portions in an upstream.rev scratch tree.
// The original release executables and the host fixtures stay separate.
import fs from 'node:fs'
import path from 'node:path'
const upstream = process.argv[2]
function engine(name, build) {
  const file = 'contracts/' + name + '-cell-type/src/entry.rs'
  const text = fs.readFileSync(path.join(upstream, file), 'utf8')
  function part(first, next) {
    const i = text.indexOf(first)
    const j = next ? text.indexOf(next, i + first.length) : text.length
    if (i < 0 || j <= i) throw Error(name + ' ' + first)
    return text.slice(i, j)
  }
  fs.writeFileSync(file, build(part))
}
engine('reverse-record-root', part =>
  part('use alloc::boxed', '    debug!("====== Running') +
  `    let input_cells = [0usize];
    let output_cells = [0usize];
` +
  part('            let mut prev_root', '\n        }\n        _ => return Err') +
  `    Ok(())
}
` + part('fn gen_smt_value'))

// Account availability, price/discount schedules, Unicode character sets,
// preserved names and initial record policy. The parent checks the request
// group, relative height, refund flows and proposal handoff.
engine('pre-account', part =>
  part('use alloc::boxed', '    util::is_system_off') +
  part('            let config_main', '            verifiers::common::verify_cell_dep_number') +
  part('            let (input_apply_register_cells', '            verifiers::common::verify_cell_number(') +
  part('            let (input_cells, output_cells)', '            verifiers::common::verify_cell_number("PreRegisterCell"') +
  part('            let index = &input_apply_register_cells', '            assert!(') +
  part('            let data = high_level::load_cell_data(output_cells', '\n        }\n        Action::RefundPreRegister') +
  `
    Ok(())
}
` + part('fn verify_account_id'))

// Linked-list proofs and materializing the complete set of new and existing
// accounts. The proposer refund must follow the confirmation proof.
engine('proposal', part =>
  part('use alloc::borrow', '            if parser.action == Action::Propose') +
  part('            let dep_cell_witness;', '            let config_proposal_reader') +
  part('            let input_cell_witness = util::parse_proposal', '            debug!("Check if the ProposalCell') +
  part('            verify_proposal_execution_result(', '        Action::RecycleProposal') +
  part('        _ => return Err(code_to_error!(ErrorCode::ActionNotSupported))'))

// Rule parser, SMT transitions, authorizations and signed mint / renewal
// lists. No enable, recycle or profit collection actions in this engine.
engine('sub-account', part =>
  part('use alloc::borrow', '    util::is_system_off') +
  `    match parser.action {
        Action::ConfigSubAccount => action_config_sub_account(),
        Action::UpdateSubAccount => action_update_sub_account(),
        _ => Err(code_to_error!(ErrorCode::ActionNotSupported)),
    }
}

fn action_config_sub_account() -> Result<(), Box<dyn ScriptError>> {
    let config_sub_account = Config::get_instance().sub_account()?;
    let output_sub_account_cells = [1usize];
    let output_sub_account_data = high_level::load_cell_data(1, Source::Output)?;
` +
  part('    let sub_account_cell_data = util::load_cell_data', '    let (input_sub_account_cells, output_sub_account_cells)') +
  `    let input_sub_account_cells = [0usize];
    let output_sub_account_cells = [0usize];
` +
  part('    let quote = util::load_oracle_data', 'fn action_collect_sub_account_profit()').slice(
    part('    let quote = util::load_oracle_data', '    let input_sub_account_capacity').length
  ) +
  part('fn verify_sub_account_capacity_is_enough'))

// The source pin fixes the line ranges. Keep the economic and approval
// predicates that operate on the upstream variable-length tables. Routing,
// grouped DID validation, peer actions, transfer/manager edits, ordinary fees
// and edit throttling live in the parent.
engine('account', part => {
  const source = part('use alloc::boxed').split('\n')
  const lines = (a, b) => source.slice(a - 1, b).join('\n') + '\n'
  return lines(1, 34) + `    match parser.action {
        Action::EditRecords => {
            let (_, outputs) = util::load_self_cells_in_inputs_and_outputs()?;
            let data = util::parse_account_cell_witness(outputs[0], Source::Output)?;
            verifiers::account_cell::verify_records_keys(data.as_reader().records())?;
        }
` +
    // Renewal pricing and profit allocation.
    lines(105, 113) + lines(117, 120) + lines(126, 285) +
    // Expired account removal and status recovery.
    lines(293, 298) + lines(307, 311) + lines(313, 515) +
    lines(537, 541) + lines(544, 699) +
    // Initial sub-account funding and Dutch auction settlement.
    lines(705, 710) + lines(719, 861) +
    lines(869, 881) + lines(889, 1060) +
    // Approval protocol, including protection/delay windows and transfer.
    lines(1207, 1208) + lines(1212, 1214) + lines(1228, 1231) + lines(1249, 1427)
})
