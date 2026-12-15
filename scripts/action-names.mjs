// SPDX-License-Identifier: MIT
// Check the packed comparisons against the original DAS action spellings.
// The last word overlaps for non-multiples of four/eight. The exact byte
// length is always checked before a read. No prefixes or aliases are accepted.
import fs from 'node:fs'
const names={
Config:'config', Retract:'retract_reverse_record', Buy:'buy_account', Test:'unit_test',
Transfer:'transfer_account', Manager:'edit_manager', Records:'edit_records', Sell:'start_account_sale', Unlist:'cancel_account_sale', ReviseSale:'edit_account_sale', Offer:'make_offer', ReviseOffer:'edit_offer', Cancel:'cancel_offer', Accept:'accept_offer', Enable:'enable_sub_account', Update:'update_sub_account', NewIncome:'create_income', MergeIncome:'consolidate_income', Confirm:'confirm_proposal', Renew:'renew_account', Recover:'force_recover_account_status', NewRoot:'create_reverse_record_root', EditRoot:'update_reverse_record_root', NewKey:'create_device_key_list',EditKey:'update_device_key_list',DropKey:'destroy_device_key_list', Mint:'mint_dp', Burn:'burn_dp', Apply:'apply_register', Refund:'refund_apply', Register:'pre_register'
}
function branch(name,op) {
  const parts=[]
  const bytes=Buffer.from(name)
  const wide=bytes.length>=8
  const step=wide?8:4
  for(let i=0;i<bytes.length;i+=step){
    const p=Math.min(i,bytes.length-step)
    const word=Buffer.from(bytes.subarray(p,p+step)).reverse().toString('hex')
    parts.push('witness::u'+(8*step)+'_le(w, '+(23+p)+') == 0x'+word)
  }
  return '    // '+name+'\n    if length == '+name.length+' && '+parts.join(' &&\n        ')+' { return Operation::'+op+'; }'
}

const text = fs.readFileSync('src/routes.cell','utf8')
const lines = Object.entries(names).map(([op, n]) => branch(n, op)).join('\n')
if (text.split('pub fn classify(')[1].split('    let w = source::input(index);\n')[1].split('\n    return Operation::Other;')[0] !== lines) {
  throw Error('Action wire names differ from src/routes.cell')
}

const other = {
  "PreRefund": "refund_pre_register",
  "Propose": "propose",
  "Extend": "extend_proposal",
  "Recycle": "recycle_proposal",
  "Init": "init_account_chain",
  "Approve": "create_approval",
  "Delay": "delay_approval",
  "Revoke": "revoke_approval",
  "Fulfill": "fulfill_approval",
  "Expire": "recycle_expired_account",
  "Configure": "config_sub_account",
  "Collect": "collect_sub_account_profit",
  "Channel": "collect_sub_account_channel_profit",
  "Bid": "bid_expired_account_dutch_auction"
}
const secondary = Object.entries(other).map(([op, n]) => branch(n, op).replace('Operation::', 'Lifecycle::')).join('\n')
if (!text.includes('\n' + secondary + '\n    return Lifecycle::Other;')) {
  throw Error('Lifecycle wire names differ from src/routes.cell')
}
