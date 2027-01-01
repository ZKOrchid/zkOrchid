# Local SDKs

Policy checks and signed receipts require the 0.4 development build. For JavaScript or TypeScript, extract the complete js directory from the SDK archive. Source checkouts use the generated runtime files from web/runtime alongside the files from sdk/js. In a browser import createRuntime from index.mjs over HTTP and call it with no arguments. In recent Node versions pass the Wasm file bytes.

```js
import { readFile } from "node:fs/promises"
import { createRuntime } from "./js/index.mjs"
const zko = await createRuntime(await readFile("./js/zkorchid_bg.wasm"))
const source = "private value: u16; public floor: u16; reveal value >= floor;"
const proof = zko.prove(source, {value: 23, floor: 18})
if (!zko.verifyPolicy(proof, source, {public: {floor: 18}, result: 1})) throw Error("Invalid claim")
```

For Python, install the native CLI and place python/zkorchid.py alongside the calling program.

```python
from zkorchid import Client
zko = Client()
source = "private value: u16; public floor: u16; reveal value >= floor;"
proof = zko.prove(source, value=23, floor=18)
if not zko.verify_policy(proof, source, {"public": {"floor": 18}, "result": 1}):
    raise ValueError("Unexpected claim")
```

The program proves existence of admissible inputs. It does not authenticate a real-world value. Both APIs support check, run, prove, verify and testnet invoice. For mainnet requests use JavaScript `invoiceMainnet` or Python `invoice_mainnet` with an `invoice mainnet` program and a matching shielded-only recipient. These methods only produce a URI. CLI or compiler errors raise exceptions. Do not accept a proof solely because verification succeeds. Require the expected source, public values and result.

Rust applications can call `zkorchid::verify_policy(&bundle, expected_source, &policy)`. Only `Ok(true)` accepts a version 4 claim. Handle both rejection and errors. Keep the trusted source and policy separate from the incoming proof.

## Signed expense receipts

A trusted issuer can generate a proof from its own expense records and sign a request for a specific recipient. Use a Web Crypto implementation with Ed25519 support. The verifier supplies an independently trusted issuer public key, a fresh random 32 byte challenge encoded as 64 lowercase hex digits, a destination, a policy and a reviewed copy of `split.zko`.

```js
// Issuer side. Use records from the issuer's own system.
const receipt = await zko.issueReceipt(source, inputs, recipient, challenge, issuerKey)

// Verifier side. Only use the URI returned after all checks succeed.
const policy = { public: { people: 4, cap: 300000 }, result: 250000 }
const uri = await zko.verifyReceiptOnce(receipt, source, policy, recipient, challenge, publicKey, consume)
```

The public result is the exact requested amount in zatoshis. A nonpositive or invalid amount fails. The returned URI discloses the recipient and amount. A receipt contains the proof bundle and a Base64 signature. The signature covers a domain label, the challenge, the canonical ZIP 321 request and the proof bytes encoded in the bundle. Every public field and the source must also pass the policy check. Reject errors and discard any externally supplied payment link.

Keep issuer keys in the issuer's signing environment. Do not let a user choose the issuer's program or supply unverified costs. A signature authenticates the issuer's statement. The issuer can still make a mistake or lie. The application must expire challenges, store them per request and atomically consume each once before acting. Pass a trusted `consume(challenge)` function that atomically deletes one outstanding, unexpired challenge for this request and returns true only when it succeeded. A database transaction can use `DELETE ... WHERE challenge = ? AND expires_at > CURRENT_TIMESTAMP RETURNING challenge` with a unique challenge column. The SDK calls it after verification. Only the first successful caller gets the URI. Use `verifyReceipt` for inspection without consumption. Only the wallet can approve payment. See `scripts/sdk-test.mjs` in the source archive for a complete local round trip.

## Rust wallet adapter

From the extracted SDK archive run `cargo test --locked --manifest-path rust/sdk/wallet/Cargo.toml`. In the complete source tree omit the initial `rust/`. The first build needs Cargo, a C compiler, a platform linker and access to the crate dependencies. The test runs offline with an in-memory SQLite wallet and locally generated blocks. It checks the recipient, amount and missing spend signature of an unsigned Sapling payment and rejects an invalid address and an invoice that leaves no funds for fees. Live testnet settlement remains untested.

To integrate, add `zkorchid-wallet` as a Cargo path dependency pointing to `rust/sdk/wallet` in the extracted SDK. Keep the containing `rust` directory intact. Use a compatible zcash_client_backend 0.26 wallet and rand_core 0.10 RNG.

Call `zkorchid_wallet::prepare_testnet` with a synchronized testnet wallet implementing WalletWrite, InputSource and WalletCommitmentTrees, its account ID, a compatible cryptographic RNG, an invoice program and a shielded-only testnet address. The caller must enforce wallet network selection and protect the returned PCZT bytes. The SDK selects shielded inputs with the backend’s default confirmation policy and ZIP 317 fees. Single-step proposals only. No signature or broadcast is requested. An unsigned PCZT includes sensitive information. It is not intended to be shared like a proof file.


After receiving a payment, call `check_testnet_receipt(db, account, txid, source, recipient, earliest, confirmations)`. Use a trusted, current testnet wallet, a fresh receiving address per invoice, the first eligible block height and a nonzero confirmation count. The wallet must have the full mined transaction and be scanned through its known tip. The function returns the depth only for a single matching incoming shielded output of the exact amount. A wallet can have a stale tip. Check freshness separately, store matched transaction IDs atomically and recheck after reorganizations.

The offline suite checks Sapling, Orchard and Ironwood receipts. Orchard and Ironwood use the same receiver in a Unified Address. The tests exercise each pool separately and check that a different invoice amount fails. The Sapling case also checks the recipient, earliest eligible block and minimum depth.

To inspect the published mainnet transaction from the SDK archive, run `cargo test --locked --manifest-path rust/sdk/wallet/Cargo.toml --test mainnet -- --include-ignored --nocapture`. This separate test uses curl and OpenSSH, reads only public data from the Zcash Foundation's lightwalletd service and does not open a wallet. See the [technical review guide](https://github.com/ZKOrchid/zkOrchid/blob/main/docs/review.md) for the scope of each check.

Review all recipient, network, fee and change details in a trusted wallet. The caller controls authorization, transaction proving, signing, broadcast and confirmation. The test harness uses zcash_client_sqlite 0.24 as a development dependency only. Keep it in memory and never load external wallet files into it. See RUSTSEC-2026-0459 for the bundled SQLite advisory.
