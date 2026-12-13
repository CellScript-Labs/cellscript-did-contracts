# CellScript feedback register

## Authoring v16 · Migration evidence

All 2 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

The [public compiler](compiler.rev) is 1f465296. The [research compiler](research/admission/compiler.rev)
is c4a998a8. Run `./scripts/check.sh` for the public measurements or
[the research replay](research/admission/README.md) for both. No compiler
source was changed in this project. The results below separate measured
costs, SDK scope and translation constraints.

## DID-01 · Shared validation retains an unreachable operation

**Medium, optimizer issue candidate.** A two-transition native entry
selects application or refund using a group count. A second entry can
also select pre-registration through a raw action record. Moving the
pre-registration arm into the shared private validator leaves additional
code in the native executable on 1f465296.

The [source control](tests/pair.rs) moves just that branch. All 45 native
intents keep their exits. [The control](docs/controls.json) takes 15,168
bytes versus 14,240 in [the selected build](docs/results.json). Application
and refund each cost 232 additional cycles. The ordinary refund uses
6,336 versus 6,192 stack bytes. The current source keeps the wire-only
branch in its entry.

A generic optimization could propagate the finite set of operation values
through a private call when compiling a single entry. Require preservation
of observable failure order and peer checks on the other entry. Retain
both artifacts and whole-group execution controls as acceptance criteria.

## DID-02 · Refund stack remains higher than the original

**Medium, measured cost and compiler regression candidate.** In the
`refund` fixture, 1f465296 uses 6,192 native stack bytes and 6,704 wire
bytes against Rust's 3,344. Disabling inlining raises native consumption
to 7,264. With the same native source and normalized intents, c4a998a8
uses 6,272, an increase of 80 bytes even as ELF shrinks by 144 bytes.
On `apply` the same change lowers stack from 5,216 to 4,224 bytes.
See [the research VM results](research/admission/results.json).

The desired compiler behavior is reuse of short-lived Script and hash
buffers whenever their lifetimes do not overlap. A frame-allocation
comparison should identify the actual cause before attributing the
difference to any pass. Keep per-path stack limits separate from code
size and touched-page measurements. No stack exhaustion was observed.

## DID-03 · A legacy action witness is distinct from a signing slot

**Medium, cross-protocol interoperability requirement.** Inspect
`run.trials.rust.stages[0].tx.witnesses` in [the signed archive](docs/signed.json).
Witness zero is an 85-byte secp256k1 WitnessArgs. The following 41-byte
DAS action is raw data, signed as an additional witness. The refund uses
a 39-byte record. A standard WitnessArgs codec alone cannot preserve
these records. Re-encoding them would invalidate the signature.

The public wire entry reads exact bytes. The native entry derives intent
from the group, leaving the wallet witness untouched. The c4a998a8
admission exercise targets the latter. No claim is made that either
SDK admits the historical transactions. This is a transport and coverage
requirement for the generic [Witness discussion](https://github.com/CellScript-Labs/CellScript/issues/144).
Retain raw bytes and slot order. Only promise verified signing when the
actual message coverage is known.

## DID-04 · Deployment-specific configuration and dynamic map views

**Medium, translation boundary.** Run the `apply-other-config`,
`apply-disabled` and `refund-changed-schedule` cases. Both scripts validate
the exact deployment identity, reject a disabled main config and accept
a correctly updated wait. The original Rust contract parses a variable
map of typed main fields. The translation pins that snapshot and parses
only the fixed refund schedule dynamically. A different active layout
requires a new review and currently fails the main hash comparison.

The program also spells small byte reads for Molecule action fields and
uses literal hashes derived by [the profile tool](examples/profile.rs).
A bounded, typed view with explicit offsets, exact widths and a
deployment manifest would reduce maintenance. Preserve the data source
and provenance through helper calls. No intrinsic specific to .bit is
needed. This limitation does not establish that alternative encodings
are impossible in CellScript.

## DID-05 · Evidence for a grouped refund

**Medium, proof coverage.** Compare `refund-batched`, `refund-split`,
`refund-under` and `refund-redirect` with the [public ProofPlan summary](docs/compiler.json).
The strict reports have zero issues. EffectFacts record Lock and capacity
reads. These facts alone do not certify that the sum of outputs for the
original owner covers the grouped inputs less at most one CKB. The
program enforces the condition at runtime and the differential fixtures
exercise it.

An independent proof of a keyed capacity sum with a maximum deduction
would improve assurance across refund and exchange protocols. Keep
runtime coverage, local artifact checks and external Lock execution
distinct. No unsound checker acceptance was observed.

## DID-06 · Failure diagnostics and release reporting

**Low, compatibility and tooling.** The selected 94 pairs have equal
exit codes, including typed-payment rejection -80 and system-off -1.
The unsigned action return uses 176 and 255 for those low bytes.
An unsupported main snapshot currently shares the system-off code.
A typed, scoped error mapping would improve reporting for signed
integer exits. This is a use case for the generic
[Failure ABI discussion](https://github.com/CellScript-Labs/CellScript/issues/143).
Exact error text and parity beyond these fixtures remain unverified.

The pinned public compiler also produces a dependency deprecation
warning at `src/cli/commands.rs:1402` in the node workspace. The local
projects pass Clippy with warnings denied. Replace deprecated digest
slice access in a coordinated compiler update.

## 0.40 deployment identity · High for deployed clients · b52e7e278

Run [the signed comparison](research/current/) against the previous admission study. Rebuilding the same source changes the identity of 1 program. Keep the old dependencies available to spend existing Cells. A fresh deployment needs its own builders and signatures. Each assurance mode rebuilt 2 signed transactions exactly. The ELF shrank by 88 bytes. The measured effects, proof counts and admission outcomes agree. No in-place migration is claimed.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.
