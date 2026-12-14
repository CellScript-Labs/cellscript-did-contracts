# Developer and Architect admission

The [evidence](evidence.json) binds [the signed archive](../../docs/signed.json),
[compiler 246a0694](compiler.rev), [SDK 1fbf3d4c](sdk.rev), the [frozen
package](package/Cell.lock) and [registration source](../../src/app.cell).
The public and admission builds must agree on the 14,008-byte ELF and
the exact code hash in the receipt. The [prior signed study](signed.json)
belongs to its own compiler and deployment.

The [research VM run](results.json) covers all 45 native application and
refund fixtures against the [public intent records](../../docs/results.json).
All exits agree with the original Rust results. Ordinary application and
refund Type execution cost 25,078 and 45,945 cycles. The observed stack
is 2,144 and 3,152 bytes respectively. The new ProofPlan has 52 runtime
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

Run `./research/admission/replay.sh` from the root with Node.js 22.18.0.
The script verifies the default suite and both SDK modes. It compares
the admission ELF and every VM observation with the default run before
checking the stored ledger. CI runs the same command.

For an optional fresh chain, run `./scripts/node.sh --admission` after
replay with the [node prerequisites](../../docs/SIGNED.md). The driver
creates fresh keys and records new transaction identifiers.
