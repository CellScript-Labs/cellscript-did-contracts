# Signed application and refund

The [public receipt archive](signed.json) comes from a fresh
[CKB f7fa443](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea)
integration chain. [A second deployment](../research/admission/signed.json)
uses a different compiled application ELF and fresh signatures. Each
chain includes six committed transactions beyond the mining rewards.

## Deployment and authorization

The [node driver](../node/src/main.rs) starts a local process from the
pinned integration spec. It checks the reported chain and rebuilds the
[Config code Type ID](../examples/profile.rs) from the first actual
miner input and output index zero. Genesis supplies the secp256k1
implementation and dep group. The devnet's always-success Lock spends
mining rewards to deploy code and fund users. It never authorizes an
application or refund.

Deployment output zero stores the original Config ELF under a genuine
Type ID. Outputs one and two store the original and native application
ELFs. The three code Cells use the administration Lock. Output three
funds the administrator. Outputs four and five each fund 300 CKB to the
same fresh user's secp256k1 Lock. The signing key stays in memory. The
fixed administration key is a public integration fixture with no other use.
Never send assets to the fixture key.

The administrator signs a transaction producing both the active main
configuration and the refund schedule. Both use the original Config
contract under the deployed Type ID. The main data matches the original
development fixture. The separately authorized schedule sets a 12-block
maximum instead of the upstream development example's 5,760 blocks.
Application and refund code read this number at runtime. This is a local
schedule, without a claim about elapsed time on another network.

Each user transaction has one input. The application stores the CKB
hash of the owner's Lock arguments and `example.bit`, as used by the
[upstream preimage rule](https://github.com/dotbitHQ/did-contracts/blob/5186304bd7d1f5b8b8507b6d46a121883d31b050/contracts/pre-account-cell-type/src/entry.rs#L347-L365).
It places 299 CKB in the application Cell. The refund spends that same
live Cell with relative height 12 and sends 298 CKB to the same owner.
Each transaction pays exactly one CKB in this example. The node generates
12 actual blocks after each application before submitting the refund
through the ordinary transaction pool. It checks the committed outputs,
spent inputs, witnesses and transaction hash. The recorded heights in
both trials are 102 for deployment, 105 for configuration, 108 and 123
for Rust, then 126 and 141 for native.

Each signature commits to the raw transaction hash, the length-prefixed
WitnessArgs with a zeroed 65-byte signature, then every length-prefixed
extra witness. Rust application and refund append the original raw DAS
ActionData. So does the admin configuration. The native application
profile needs only the owner's 85-byte WitnessArgs.

## Results

| Archive and step | Lock cycles | Type cycles | Transaction cycles |
| --- | ---: | ---: | ---: |
| Public Rust apply | 1,716,304 | 114,473 | 1,830,777 |
| Public Rust refund | 1,734,312 | 154,618 | 1,888,930 |
| Public native apply | 1,700,037 | 22,633 | 1,722,670 |
| Public native refund | 1,685,098 | 46,842 | 1,731,940 |
| Research Rust apply | 1,696,247 | 114,473 | 1,810,720 |
| Research Rust refund | 1,687,818 | 154,618 | 1,842,436 |
| Research native apply | 1,702,316 | 22,526 | 1,724,842 |
| Research native refund | 1,699,428 | 46,761 | 1,746,189 |

Compare Type cycles separately. Fresh signatures and transaction hashes
change verification cost. Each chain also has 14 rejected dry runs across
Rust and native. Each implementation rejects a short commitment, missing
main config, missing signature, missing schedule, incorrect relative
height, one-shannon underpayment and redirected refund. All Type controls
are freshly signed. The missing-signature control isolates the owner Lock.
The wrong-height dry run checks Script semantics. Timing evidence comes
from the actual committed refund heights.

## Replay

```sh
./scripts/replay-signed.sh
CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh
```

A fresh node writes under `target/devnet.*`. Without `CKB_BIN`, the
wrapper builds the pinned CKB checkout using Rust 1.95.0 and its native
build prerequisites. The default public replay needs no node binary.

[Offline verification](../node/src/receipts.rs) rebuilds genesis and
its dep group, restores the omitted code bytes from their SHA-256 pins,
recomputes the deployment hash and Type ID, and reconstructs each expected
state transition. It recovers the signer, checks transaction commitments
against the archived headers and cellbases, enforces height differences,
reruns all five signed transactions and measures each Script group.
Every rejected transaction is rechecked with the recorded Script and
exit. Seven archive mutations must fail. Offline replay trusts the
archived funding origin and headers as local observations. It cannot
establish independent chain finality or replay the historical network.
