# Developer and Architect admission

The [evidence](evidence.json) binds [the signed research archive](signed.json),
[compiler c4a998a8](compiler.rev), [SDK 1fbf3d4c](sdk.rev), the [frozen
package](package/Cell.lock) and [registration source](../../src/app.cell).
The public compiler produces 14,240 bytes. The research compiler produces
14,096 bytes. Both research modes agree on the new ELF. The experiment
therefore uses a separate code Cell, chain and fresh owner signatures.

The [research VM run](results.json) covers all 45 native application and
refund fixtures against the [public intent records](../../docs/results.json).
All exits agree with the original Rust results. Ordinary application and
refund Type execution cost 25,118 and 45,989 cycles. The observed stack
is 4,224 and 6,272 bytes respectively. The new ProofPlan has 52 runtime
records and zero strict issues. Different compiler versions can change
the granularity of reported obligations.

## What is checked

Developer mode recompiles the frozen package. Architect mode independently
checks the generated ELF, metadata, lowering record and source map. Both
read their own generated TypeScript builder manifests. The [driver](src/main.rs)
binds exact input and output Cells, capacity, the active Type role, ordered
dependencies, network and witness commitment to a Recipe. The application
uses the Type on output zero and the refund uses it on input zero.

| Transaction | Signed size | Developer | Architect |
| --- | ---: | --- | --- |
| Native application | 510 bytes | Exact materialization | Exact materialization |
| Native refund | 462 bytes | Exact materialization | Exact materialization |

Each mode reproduces the complete signed Molecule bytes, including the
owner's single WitnessArgs, the refund Since and one CKB fee. Controls
exercise wrong Recipe arguments, stale signature commitments, dependency
reordering, an empty artifact inventory and mixed assurance. The
administrator, wallet and external Rust contracts remain outside the
admitted Type artifact. The [node replay](../../docs/SIGNED.md) checks
their actual behavior separately. This study does not admit or rewrite
the legacy raw action witness.

## Reproduce

Use a local Git repository containing the exact research commit. The
second argument can point to a checkout containing the pinned Rust SDK.
If omitted, the script fetches that SDK. The wrapper extracts committed
files into an isolated build directory. It leaves the provided repositories
untouched.

```sh
./research/admission/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh --admission
```

The first command reruns the public checks, rebuilds both assurance paths,
compares the portable report, checks the additional VM cases and verifies
the archived signed transactions. The second starts a new disposable
chain. Different signatures and transaction IDs are expected. The public
CI path runs independently of the research compiler.
