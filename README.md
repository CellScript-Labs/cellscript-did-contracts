# .bit registration deposits in CellScript

[Signed replay on 0.40](research/checked-v17/) covers 2 entries and 115 proof records in each admission mode. Both modes passed 20 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

**[0.40 deployment replay](research/admission/)** · Each assurance mode reconstructed both signed native transactions exactly. The 14,008-byte native program is also the default build.

An independent Grand Translation implementation of the application and
refund stages in [dotbitHQ/did-contracts at 5186304](https://github.com/dotbitHQ/did-contracts/tree/5186304bd7d1f5b8b8507b6d46a121883d31b050).
The [original MIT license](docs/LICENSE.upstream) credits the DAS Team.
New work is [MIT](LICENSE). See [authorship and project history](NOTICE.md).

**Research status.** Both implementations pass all seven unmodified
application-contract tests. All 94 paired CKB-VM executions agree on
verdict and exit within the [tested scope](docs/VERIFICATION.md).
A real owner signs an application, waits for the configured period and
receives a refund on an isolated [local CKB chain](docs/SIGNED.md).
Account creation, name ownership, renewal, sales and the remaining DID
contracts are outside this result. Production use and deployment require
separate review and authorization.

## Maintainer Invitation

We invite the original authors and maintainers to claim this independent
implementation, contribute to its development or take over long-term
maintenance. We would be happy to arrange maintainer access, hand over
responsibilities and, by mutual agreement, transfer the repository and
its history to your preferred GitHub organisation. We can continue to
support the work through CellScript compiler and developer tool
improvements. Until agreed, this project implies no upstream endorsement
or affiliation.

## How the two entries work

[One source module](src/app.cell) builds two distinct Type Scripts.
Both implement the business checks directly and neither calls a Rust
application verifier.

| Entry | Transaction interpretation | Experimental boundary |
| --- | --- | --- |
| `verify` | Application when the group has no inputs. Refund otherwise. | Native two-transition protocol. The payment Lock owns the witness. A real Config contract on the integration chain controls the waiting period. |
| `interoperable` | One canonical DAS ActionData witness for `apply_register`, `refund_apply` or the application side of `pre_register`. | Pinned upstream development identities and templates. This entry handles the presence check for the pre-account peer. It does not implement the peer. |

Both require an authenticated main configuration with the pinned data
digest. A new main configuration, an existing user Cell or a different
deployment needs its own compatibility review. Preserve original code
dependencies for outstanding applications. The new Script cannot replace
the Type Script that a live Cell already names.

## Reproduce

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
