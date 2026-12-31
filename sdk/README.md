# Local SDKs

For JavaScript or TypeScript, extract the complete js directory from the SDK archive. Source checkouts use the generated runtime files from web/runtime alongside the files from sdk/js. In a browser import createRuntime from index.mjs over HTTP and call it with no arguments. In recent Node versions pass the Wasm file bytes.

```js
import { readFile } from "node:fs/promises"
import { createRuntime } from "./js/index.mjs"
const zko = await createRuntime(await readFile("./js/zkorchid_bg.wasm"))
const source = "private value: u16; public floor: u16; reveal value >= floor;"
const proof = zko.prove(source, {value: 23, floor: 18})
if (!zko.verify(proof, source) || proof.public.floor !== 18 || proof.result !== 1) throw Error("Invalid claim")
```

For Python, install the native CLI and place python/zkorchid.py alongside the calling program.

```python
from zkorchid import Client
zko = Client()
source = "private value: u16; public floor: u16; reveal value >= floor;"
proof = zko.prove(source, value=23, floor=18)
assert zko.verify(proof, source) and proof["public"]["floor"] == 18 and proof["result"] == 1
```

The program proves existence of admissible inputs. It does not authenticate a real-world value. Both APIs support check, run, prove, verify and testnet invoice. CLI or compiler errors raise exceptions. Do not accept a proof solely because verification succeeds. Require the expected source, public values and result.

## Rust wallet adapter

From the extracted SDK archive run `cargo test --locked --manifest-path rust/sdk/wallet/Cargo.toml`. In the complete source tree omit the initial `rust/`. The first build needs Cargo, a C compiler, a platform linker and access to the crate dependencies. The test runs offline with an in-memory SQLite wallet and locally generated blocks. It checks the recipient, amount and missing spend signature of an unsigned Sapling payment and rejects an invalid address and an invoice that leaves no funds for fees. Live testnet settlement remains untested.

To integrate, add `zkorchid-wallet` as a Cargo path dependency pointing to `rust/sdk/wallet` in the extracted SDK. Keep the containing `rust` directory intact. Use a compatible zcash_client_backend 0.26 wallet and rand_core 0.10 RNG.

Call `zkorchid_wallet::prepare_testnet` with a synchronized testnet wallet implementing WalletWrite, InputSource and WalletCommitmentTrees, its account ID, a compatible cryptographic RNG, an invoice program and a shielded-only testnet address. The caller must enforce wallet network selection and protect the returned PCZT bytes. The SDK selects shielded inputs with the backend’s default confirmation policy and ZIP 317 fees. Single-step proposals only. No signature or broadcast is requested. An unsigned PCZT includes sensitive information. It is not intended to be shared like a proof file.


Review all recipient, network, fee and change details in a trusted wallet. The caller controls authorization, transaction proving, signing, broadcast and confirmation. The test harness uses zcash_client_sqlite 0.24 as a development dependency only. Keep it in memory and never load external wallet files into it. See RUSTSEC-2026-0459 for the bundled SQLite advisory.
