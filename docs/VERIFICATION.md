# Registration deposit verification

## Reference and claims

The reference is [apply-register-cell-type 1.1.0](https://github.com/dotbitHQ/did-contracts/blob/5186304bd7d1f5b8b8507b6d46a121883d31b050/contracts/apply-register-cell-type/src/entry.rs).
A user stakes CKB by placing a 32-byte commitment in a new application.
If it expires, the user spends those Cells with a relative height and
gets the capacity back, less a bounded total deduction. The user Lock
independently authorizes the spend.

The [module](../src/app.cell) contains two independently selectable
actions. Their scope is a fixed main configuration, canonical development
Script identities and two explicit placements of the operation. The
upstream development wrapper chooses the action through a raw witness.
The native profile derives its two permitted transitions from group shape.
The two actions have no entry arguments. The native entry never reads
the wallet's witness. No application check invokes external code.
A shared context, the real Lock and the original Config contract remain
external dependencies in [the signed trials](SIGNED.md).

| Rule | Checked behavior |
| --- | --- |
| Main configuration | Select the last matching Config Type hash including its four-byte DataType argument 104. Require the pinned active ConfigCellMain data hash. A disabled snapshot is rejected. |
| Application | Empty input group, one output in this group at absolute index zero, exactly 32 data bytes. The application contract only checks the length. The separate pre-account contract checks the hash preimage. |
| Refund group | Nonempty input group, empty output group. Every request has the first request's Lock identity and the exact configured relative block-height Since. |
| Schedule | Select DataType 101, require version zero and the two-u32 ConfigCellApply table. Read its maximum at byte 17. Both 5,760 and 12 are exercised. |
| Capacity | Sum all consumed group capacities. Sum all outputs with the same complete Lock hash. The second sum must cover the first less one CKB in total. Multiple outputs and unrelated funding are allowed. |
| Payment typing | For development DAS Lock outputs the upstream rule tests the first owner byte for both roles. Value 5 requires the exact balance Type with no arguments, or an allowed account, sale, offer, reverse-record or DPoint Type ID. |
| Pre-registration | The wire entry only checks for the expected pre-account Type on an output, as the application-side handshake requires. |

The same-group and refund identity checks rely on CKB's Script hashes.
Both profiles use the full Script identity including arguments for the
application group. The development Lock rule mirrors the original
[owner-byte selection](https://github.com/dotbitHQ/did-contracts/blob/5186304bd7d1f5b8b8507b6d46a121883d31b050/libs/das-core/src/verifiers/balance_cell.rs).
Changing how the manager is interpreted would need a separately reviewed
protocol change.

## Evidence and boundaries

[The reference build](../scripts/upstream.sh) extracts a temporary Git
archive, vendors the locked dependencies and compiles unmodified guest
sources on nightly-2023-12-04. The C dependencies use Zig 0.14.1.
Source and vendor paths are remapped for stable ELF digests. The dev
profile uses the original `.env.dev`. The local profile changes only
[three deployment values](../scripts/local.env). Both builds use the
`dev` feature, release optimization and the upstream RISC-V linking
flags, with symbol stripping. [Four SHA-256 values](reference.sha256)
bind the reference binaries.

The unchanged [seven upstream application tests](upstream.txt) run twice
on Rust 1.74.0. They select either the original binary in the release
slot or the CellScript wire binary in the debug slot. Both pass seven,
including the asserted failure codes. The other 548 upstream tests are
filtered out. The successful original test transactions cost 131,332 and
175,158 cycles with Rust, then 27,700 and 53,028 with CellScript. Their
fake Locks and test-only Type ID fixtures are preserved. Only after those
runs does a temporary [capture test](../scripts/capture.rs) export the
original template bytes for comparison with [the fixture profile](profiles.json).

[Independent fixtures](../tests/pair.rs) use ckb-testtool 1.1.1, CKB-VM v2
Data2, deterministic outpoints, a 100 million cycle cap and controlled
inert fee Locks and peer programs. These test Script behavior in isolation.
Only the selected application group runs the reference or translated ELF.
For the wire trials both sides see identical ActionData. For the native
trials only Rust receives the extra ActionData, and the equivalent native
transaction leaves the witness to the Lock. A normalized intent digest
holds input bodies, data, capacities, Since, other dependencies, Script
arguments and shared witnesses constant. It substitutes only the measured
code identity and omits the translated operation witness in native pairs.
All digests must be distinct within each profile.

| [Paired results](results.json) | Accept | Reject | Same verdict | Same exit |
| --- | ---: | ---: | ---: | ---: |
| Wire development | 18 | 31 | 49/49 | 49/49 |
| Native local | 17 | 28 | 45/45 | 45/45 |

The two profiles share scenarios. These counts describe executions.
Tests include wrong global positions, multiple group inputs, mismatched
owners, split refunds, one-shannon boundaries, alternate schedules, case
ordering when multiple rules fail, omitted configuration and typed DAS
payments. Seven additional decoder checks cover an absent, duplicated,
truncated or altered record, including its tag, offset, spelling and
parameter length. Those are local scope checks. No broad equivalence
claim is made for malformed witnesses.

The historical Config parser can handle other active main tables and
more config kinds. Here a changed main snapshot fails closed, including
a legitimate upgrade. Config dependencies outside the two exact hashes
are ignored. The test domain excludes malformed or unknown sibling
configurations, other schema versions, noncanonical parameters and arbitrary
additional DAS records. The wire entry rejects unsupported operations.
The native entry does not route a pre-registration. Its deposits therefore
cannot be advertised to clients expecting the complete registration flow.
The handshake cases use inert peers with test identities and provide no
evidence of a successful name registration.

## Measured costs

The [fixture report](results.json) checks actual group exit and cycles
against single-step tracing for every execution. It records stack usage
and touched guest pages for the measured Type group. These are observed
per-path values. Touched pages include loaded guest data and code.
Neither metric estimates host process memory or a universal peak bound.
Whole-transaction cycles are recorded for accepted cases. No cross-profile
wallet cost inference is made from these synthetic transactions.

| Entry and case | Rust cycles | CellScript cycles | Rust stack B | CellScript stack B | Rust touched B | CellScript touched B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Wire application | 122,434 | 23,411 | 8,368 | 2,064 | 663,552 | 24,576 |
| Wire refund | 158,002 | 38,586 | 3,344 | 3,200 | 655,360 | 24,576 |
| Native application | 122,455 | 18,827 | 8,368 | 1,808 | 663,552 | 24,576 |
| Native refund | 158,023 | 33,472 | 3,344 | 3,088 | 655,360 | 24,576 |
| Native batch refund | 164,269 | 36,424 | 3,344 | 3,088 | 655,360 | 24,576 |

Both Rust ELFs are 116,144 bytes. The public native and wire ELFs are
14,152 and 16,408 bytes. Assuming a code Cell with a 20-byte Lock argument
and no Type, each needs the ELF length plus 61 CKB of occupied capacity.
This gives 116,205 CKB for Rust, 14,213 for native and 16,469 for wire.
The node experiments deliberately fund additional capacity. The narrower
configuration and witness contracts account for part of the difference.

[Two controls](controls.json) each run all 45 native cases on the same
compiler. Moving the pre-registration branch into shared validation produces
the same native ELF and costs on this pin. Disabling inlining adds 96 ELF
bytes, 35 application cycles and 54 refund cycles. The application stack
increases by 32 bytes, while refund stack decreases by 352 bytes.

## Verification coverage

[Compiler evidence](compiler.json) binds source, ELF, ProofPlan and
EffectFacts to the [public compiler revision](../compiler.rev). The
independent checker validates artifact binding, structure, lowering and
typed semantics. Strict metadata checks report zero issues across 65
native and 78 wire runtime records. Inferred context reads include
configuration data and Type identity, group membership, Lock, Since and
capacity. Only the wire entry adds a witness read. Neither entry declares
process calls or lifecycle effects. The grouped sum and authorization
obligations still need the executed tests and external Lock validation.
The artifact checker explicitly leaves semantic equivalence unclaimed.

The [admission replay](../research/admission/README.md) and
[v17 SDK replay](../research/checked-v17/) describe their pinned builds.
The [full V1 comparison](SUITE.md) runs separately from these two profiles.
