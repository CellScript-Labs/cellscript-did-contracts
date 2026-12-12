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

From the repository root, fetch [public commit c4a998a8](https://github.com/CellScript-Labs/CellScript/commit/c4a998a866828cec0de1178e6cda8c3317b345a0)
by its full hash. The detached checkout is independent of the current
branch tip. The replay script fetches the pinned Rust SDK. To reuse
a local SDK checkout containing the exact revision, pass its path as
the second argument.

```sh
pin=$(cat research/admission/compiler.rev)
compiler="$PWD/.deps/CellScript-$pin"
git init --quiet "$compiler"
git -C "$compiler" fetch --depth=1 --no-tags https://github.com/CellScript-Labs/CellScript.git "$pin"
git -C "$compiler" checkout --quiet --detach "$pin"
test "$(git -C "$compiler" rev-parse HEAD)" = "$pin"
./research/admission/replay.sh "$compiler"
```

The replay reruns the public checks, rebuilds both assurance paths,
compares the portable report, checks the additional VM cases and verifies
the archived signed transactions. The baseline CI path runs
independently of the research compiler.

For an optional fresh chain, run `./scripts/node.sh --admission` after
replay with the [node prerequisites](../../docs/SIGNED.md). The driver
creates fresh keys and records new transaction identifiers.
