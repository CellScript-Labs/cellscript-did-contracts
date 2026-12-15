# Attribution and handover

The [upstream code](https://github.com/dotbitHQ/did-contracts/tree/5186304bd7d1f5b8b8507b6d46a121883d31b050)
is copyright (c) 2021 DAS Team under the [MIT license](docs/LICENSE.upstream).
The history of `contracts/apply-register-cell-type` credits Link, Louis Yu,
jeffjing, specerxi and zephy358. Upstream fixtures in [profiles.json](docs/profiles.json)
are derived from that revision's development test templates.
The build uses the original Cargo.lock and never writes to the upstream
checkout. Dependencies and fixture binaries retain their original terms.

The [development suite](docs/SUITE.md) derives the fifteen Type entries
from the same revision. The build extracts five verifier subsets from that
archive. The [source pins](scripts/suite.sh) also identify dotbitHQ/das-lock,
nervosnetwork/ckb-c-stdlib, nervosnetwork/secp256k1 and
dotbitHQ/libecc-riscv-optimized for the upstream test dependencies.

The upstream history records the application contract in `a533ebd`,
refunds in `23c05ab`, typed DAS Lock payment checks in `022dd09`, and
relative Since with batched refunds in `5d1b2cf`. The later sync `0cc9fbf`
was merged in the pinned commit `5186304`. The reference is a controlled
development rebuild. No historical deployment binary match is claimed.

The new contract, harness and documentation are copyright (c) 2026
CellScript Grand Translation Programme contributors under [MIT](LICENSE).
Harness code adapts MIT research utilities from [Proxy Locks](https://github.com/CellScript-Labs/cellscript-proxy-locks),
[Nostr Binding](https://github.com/CellScript-Labs/cellscript-nostr-binding),
[Unique Cell](https://github.com/CellScript-Labs/cellscript-unique-cell)
and [iCKB](https://github.com/CellScript-Labs/cellscript-ickb). Pinned
[CellScript](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8)
sources supply compilation, independent artifact checks and CKB-VM measurement.

Preserve the Git history, pins, benchmark snapshots and transaction evidence
before changing the compiler, original code or profiles. Rebuild every
changed deployment and rerun the original tests, differential harness,
signed chain and both assurance paths. Review each code identity change
with existing asset owners before considering a migration.
