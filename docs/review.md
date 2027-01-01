# Review zkOrchid

Start in a source checkout of the 0.4 development tree. Record `git rev-parse HEAD` and `rustc -Vv` with your results. Use a current stable Rust toolchain, Cargo and a C compiler. Cargo may fetch locked dependencies on first use. Once cached, pass `--offline` to Cargo to disable dependency downloads.

## Which proof are you checking?

| Question | Evidence | What remains outside the check |
| --- | --- | --- |
| Does the calculation satisfy the application’s policy? | Version 4 Halo 2 proof, a trusted program and an exact public input and result policy | Who supplied the inputs, whether they reflect real events, and whether a challenge has already been used |
| What did zkOrchid request? | [Invoice source](../examples/mainnet.zko), compiled zatoshis and [signed report](../web/mainnet.json) | The recipient was supplied privately at runtime. The transaction has no public commitment to the program that generated the request. |
| Was this transaction included? | Transaction ID, block height and block hash from a chain data provider or your own node | A remote compact block relies on that provider's view of the chain. |
| Does the public transaction contain a valid Ironwood proof? | [Transaction parser and bundle verification](../sdk/wallet/tests/mainnet.rs) using the locked Zcash libraries | Full contextual consensus validation, the wallet’s shielded receipt and attribution to zkOrchid |
| Did the expected recipient receive the requested amount? | The receiving wallet decrypts its outputs and compares the receiver and value with the invoice. | Public observers only have the project's signed account of this private check. |

## Reproduce the public mainnet check

[Transaction](https://zecblock.com/tx/70f708ddd5a909f4e85fbf9a2bfc10d37e24bd70bab3c5a4b8d0e92a72619ebf) · [Block 3,738,104](https://zecblock.com/block/3738104) · [Report](https://zkorchid.com/mainnet) · [Detached signature](../web/mainnet.json.sig)

This is a shielded self-payment between addresses in one account. The invoice requested 500,000 zatoshis. A separate wallet signed and sent the payment. The network fee was 2,000 zatoshis.

The following command requires curl and OpenSSH. It calls only `GetBlock` and `GetTransaction` on the [Zcash Foundation's mainnet lightwalletd endpoint](https://zinder.zfnd.org/docs/reference/public-endpoints). The service sees your IP address and the requested public identifiers. No wallet, viewing key or payment is required.

```sh
cargo test --locked --manifest-path sdk/wallet/Cargo.toml --test mainnet -- --include-ignored --nocapture
```

The three tests check the compiled invoice and its source digest, verify the report signature and reject a changed report, then query mainnet. The online test checks that the returned block contains the transaction ID exactly once. It compares the SHA-256 digest of the complete serialized transaction, parses the v6 transaction for the expected consensus branch, recomputes the transaction ID and fee, checks for transparent components and verifies the Ironwood bundle proof. The ordinary SHA-256 digest and the Zcash transaction ID serve different purposes.

The signing key fingerprint is `SHA256:6oM1I9gzYxRnlZJthScca0ybYiLaBqfn4fqQqEO51yg`. The test pins this fingerprint. Authenticate it independently before relying on the signer’s identity. A checkout that replaces the fingerprint could also replace the report.

For a separate chain check, query a synced mainnet node with [Zebra's JSON-RPC methods](https://zebra.zfnd.org/internal/src/zebra_rpc/methods.rs.html). Use `getblock` with height string `"3738104"` and verbosity `1`. Compare the block hash and the transaction ID list with the signed report. Use `getrawtransaction` with that transaction ID and verbosity `0`, decode the returned hex and SHA-256 hash the resulting bytes. Compare with `serialized_transaction_sha256`. The public checks cannot reconstruct the private ZIP 321 request.

## Check the wallet adapter offline

```sh
cargo test --locked --manifest-path sdk/wallet/Cargo.toml --lib
cargo test --locked --manifest-path sdk/wallet/Cargo.toml --test mainnet report_matches_invoice_source
cargo test --locked --manifest-path sdk/wallet/Cargo.toml --test mainnet report_signature -- --ignored --exact
```

The [wallet tests](../sdk/wallet/src/lib.rs) use the Zcash backend's in-memory test infrastructure. They inspect a partially created Zcash transaction (PCZT) for the expected recipient, value and unsigned input. A separate wallet transaction exercises receipt matching after a local block scan. The tests cover Sapling, Orchard and Ironwood. They do not broadcast a transaction.

The adapter checks the exact recipient, amount, earliest eligible block, scan progress and depth. Use a fresh address for each invoice. The application must check tip freshness and atomically claim the matched transaction once. Recheck after a reorganization. The adapter currently operates on testnet.

## Check the application decision

```sh
cargo test --release --locked
cargo build --release --locked
./target/release/zkorchid test examples/split.zko examples/split.json
./target/release/zkorchid check-all examples/clamp.zko
```

For a useful boundary case, 17 × 23 is 391. With a minimum of 392 the correct result is zero. The proof should verify while a policy requiring one must fail. [The CLI smoke test](../scripts/smoke.py) runs this case and also accepts the correct zero policy.

| Review target | Implementation | Checks |
| --- | --- | --- |
| Type bounds, expansion, lowering and integer semantics | [Compiler](../src/lang.rs) | [Boundary cases and arithmetic](../src/tests.rs) |
| Public inputs, assertions and quotient/remainder constraints | [Circuit and source binding](../src/proof.rs) | [Circuit tests](../src/proof.rs) and [format specification](../SPEC.md) |
| Policy decisions and historical proof versions | [Runtime](../src/lib.rs) and [CLI](../src/cli.rs) | [Policy tests](../src/tests.rs) and [legacy vectors](../tests/proofs) |
| Browser/native interchange and issuer challenges | [JavaScript SDK](../sdk/js/index.mjs) | [Interoperability tests](../scripts/sdk-test.mjs) |

The CLI and browser share the Rust implementation. Passing the same proof between them checks interoperability. Independent review of the compiler and circuits remains valuable. See [security scope](../SECURITY.md), [development commands](../DEVELOPMENT.md) and [continuous integration](../.github/workflows/checks.yml).
