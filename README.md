# .bit contracts in CellScript

[All 15 upstream development Types](docs/SUITE.md) now have CellScript entry points.
The [paired VM report](docs/suite.json) covers 543 transactions from
[dotbitHQ/did-contracts at 5186304](https://github.com/dotbitHQ/did-contracts/tree/5186304bd7d1f5b8b8507b6d46a121883d31b050).
All numeric exits, first failing groups and normalized transactions match.
Five entries require separately deployed Rust verifiers. Six original tests
fail in both runs. The report records these failures.

The [signed application and refund](docs/SIGNED.md) demonstrate one
two-transition protocol on an isolated local CKB chain. The [94 additional
VM pairs](docs/VERIFICATION.md) cover both the development wire format and
this native application. They do not certify the other Types on a node.
The upstream [MIT license](docs/LICENSE.upstream) credits the DAS Team.
See [authorship and scope](NOTICE.md). Experimental software only.

## Maintainer Invitation

We invite the original authors and maintainers to claim this independent
implementation, contribute to its development or take over long-term
maintenance. We would be happy to arrange maintainer access, hand over
responsibilities and, by mutual agreement, transfer the repository and
its history to your preferred GitHub organisation. We can continue to
support the work through CellScript compiler and developer tool
improvements. Until agreed, this project implies no upstream endorsement
or affiliation.

## Separate application and refund profiles

[One source module](src/app.cell) builds two distinct Type Scripts.
Both implement the business checks directly and neither calls a Rust
application verifier.

| Entry | Transaction interpretation | Experimental boundary |
| --- | --- | --- |
| `verify` | Application when the group has no inputs. Refund otherwise. | Native two-transition protocol. The payment Lock owns the witness. A real Config contract on the integration chain controls the waiting period. |
| `interoperable` | One canonical DAS ActionData witness for `apply_register`, `refund_apply` or the application side of `pre_register`. | Pinned upstream development identities and templates. This entry handles the presence check for the pre-account peer. The full suite uses its own V1 dispatcher and the [pre-account Type](pre/src/main.cell). |

Both require an authenticated main configuration with the pinned data
digest. A new main configuration, an existing user Cell or a different
deployment needs its own compatibility review. Preserve original code
dependencies for outstanding applications. The new Script cannot replace
the Type Script that a live Cell already names.

## Reproduce

For the 15-Type development comparison, use Node.js 22, LLD, Autotools and the toolchains below. Run `./scripts/suite.sh` and compare `target/suite.json` with [the saved run](docs/suite.json). The signed replay below targets registration deposits.

Use Linux x86-64 with Git, Bash, GNU coreutils, jq, curl, tar, xz, Clang,
LLVM, pkg-config, OpenSSL development headers and a host Rust build
environment. The scripts fetch isolated pinned checkouts, verify the Zig
0.14.1 archive and build both historical Rust profiles from source. They
use native tools and require no container daemon.

```sh
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy --target riscv64imac-unknown-none-elf
rustup toolchain install 1.74.0 --profile minimal
rustup toolchain install nightly-2023-12-04 --profile minimal --target riscv64imac-unknown-none-elf
./scripts/replay-signed.sh
```

The command runs [the core checks](scripts/check.sh) and offline signed
replay. A [fresh node run](scripts/node.sh) also needs the pinned CKB
binary or its build prerequisites. Use Node.js 22.18.0 and `./research/admission/replay.sh` for the
[Developer and Architect replay](research/admission/README.md).

The [earlier deployment](research/current/) uses a separate checkout with its original compiler and signed transactions.

See [the feedback register](CELLSCRIPT_FEEDBACK.md) for compiler,
stack, configuration, Witness and proof limitations.
