# .bit development Type comparison

[Source pin](../upstream.rev) · [compiler pin](../compiler.rev) · [transaction and artifact data](suite.json)

The test deployment replaces all 15 development Type executables together.
Ten execute directly in CellScript. Five run CellScript policy and delegate
selected actions to a pinned RISC-V verifier. All five guests are compiled
from subsets of the original MIT sources. They are part of the trusted
implementation. The compiler checks invocation and binding. It does not
prove the guest algorithms correct.

| CellScript source | Native responsibilities | Additional verifier |
| --- | --- | --- |
| [Routes](../src/routes.cell) | V1 actions and entity bindings, Config, Balance, Reverse Record and Apply Register | None |
| [DPoint](../src/point.cell) | Mint, transfer, burn, authorization and totals | None |
| [Device keys](../src/keys.cell) | Create, update and destroy key lists | None |
| [DID](../src/name.cell) | Name ordering, identity, records, capacity and expiry | None |
| [Income](../src/income.cell) | Income creation, consolidation, padding, transfers and profit checks | None |
| [Market](../src/market.cell) | Offers and sales, owner transitions, validity, payments and distributions | None |
| [Reverse Record Root](../root/src/main.cell) | Creation, operator, group and capacity checks | SMT updates, final root, conditional DAS Lock execution |
| [Pre-account](../pre/src/main.cell) | Application source and delay, V1–V3 refund commitments, refund deadlines, owner and capacity | Registration hashes, pricing, Unicode, reserved names, initial records |
| [Proposal](../proposal/src/main.cell) | Creation, extension, predecessor, confirmation height and recycling | Slice graph, resulting account set, income and confirmation refund |
| [Account](../acct/src/main.cell) | DID join, witness identity, roles, transfers, manager and record edits, throttles, peer dispatch | Record keys, renewal, recycling, status recovery, sub-account funding, auction and approval predicates |
| [Sub-account](../sub/src/main.cell) | Parent binding, configuration transition, fees and profit collection | Rule interpreter, SMT transitions, authorizations and settlement on updates |

## What ran

Run `./scripts/suite.sh` from the repository root on Linux with the [listed
toolchains](../README.md#reproduce), Clang, LLD, LLVM, Autotools, Make, jq
and Node.js 22. The default builds the compiler from the pin. For a prebuilt
copy from that revision set `CELLC` to its absolute path. An optional
`DID_ARCHIVES` directory supplies the four downloaded tarballs with the same
checksum checks. Keep the generated stage for its logs. Compare
`target/suite.json` with [the saved result](suite.json).

1. Build the original development programs and run the unchanged upstream
   host tests. The public development scripts and signature libraries are
   fixtures. No production script identities or user signatures are inferred.
2. Rebuild the host with [measurement instrumentation](../scripts/deployment.mjs).
   Sort the original price rows by key before encoding on both arms to
   prevent randomized map iteration from changing the tested bytes.
3. Compile the [five guests](../scripts/engines.mjs), replace all 15 Types,
   and run both arms. Append one code dependency per referenced guest,
   including when the action does not take the call. Preserve the existing
   indices. The normalized digest removes only these trailing dependencies
   and includes the original transaction, resolved inputs and data fixtures.
4. [Compare](../scripts/results.mjs) each test name, digest, witness lengths,
   signed exit, first failing group coordinate and Type ID. Check the ELF
   and lowering digests, metadata coverage and externally trusted calls.
   The 15 parent artifacts contain 2,997 proof records.

All three runs report **549 passing and 6 failing tests out of 555**.
The six include the Income migration, sub-account expression pricing and
four witness parser tests. The exact names are listed in the report.
These failures are retained in the comparison. The hosts submitted 543
transactions each to the paired observer. All 142 accepted transactions and
401 rejections agreed. Test counts and VM observations have different units.

## Costs

| Measurement | Upstream total | Translated total | Upstream peak | Translated peak |
| --- | ---: | ---: | ---: | ---: |
| Accepted transaction cycles | 348,126,790 | 357,943,110 | 113,841,230 | 113,231,966 |
| Accepted serialized bytes | 440,141 | 444,322 | 133,272 | 133,309 |
| All serialized bytes | 1,456,717 | 1,473,737 | 133,272 | 133,309 |
| Packed witness bytes | 909,159 | 909,159 | 131,969 | 131,969 |
| Witness payload bytes | 885,971 | 885,971 | 131,493 | 131,493 |
| Type ELF bytes | 2,696,888 | 625,872 | 423,712 | 74,536 |
| Additional verifier ELF bytes | 0 | 1,240,736 | — | 399,136 |

The translated deployment includes 1,866,608 bytes of Type and verifier
code. Common fixture libraries and Cell overhead are excluded on both arms.
The 460 added dependency references explain all 17,020 extra serialized
bytes. Peaks are maxima in each column and may occur in different cases.
The host returns no cycle count on rejection. Stack, touched memory,
instruction and syscall counts are unavailable for this multi-script run.
The separate [registration profiles](VERIFICATION.md) measure stack and
memory for their selected group only.

The results apply to these dev identities, configuration layouts and
templates. The sorted price table, pinned scripts and local VM do not
establish equivalence for arbitrary configurations or malformed inputs.
The [signed chain](SIGNED.md) exercises the dedicated deposit and refund
profile. No other Type is claimed to have passed live network acceptance.
