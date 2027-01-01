# Security and data handling

## Trust boundaries

- The playground compiles, evaluates and proves on the device. Local execution still trusts the downloaded code. Remote users should trust the serving machine and its tailnet access controls. The optional HTTP JSON API processes requests on the host, checks Host and Origin, and has no user authentication or production rate limiting. Do not expose it publicly.
- Source and comments, public inputs and the result are disclosed. Small domains, repeated queries, chosen public inputs and application metadata can reveal private data. The heuristic warnings are incomplete. Omitted input values alone are not a privacy guarantee.
- The verifier checks the specified relation, not chain state or a credential issuer. A valid proof may reveal zero. Validate expected source, public inputs, result, freshness and authorization separately. Never use a legacy proof for a new application.
- The compiler, evaluator and proof generator share a frontend. Cross-runtime agreement cannot prove that the frontend matches the intended language. Exhaustive checking is bounded. Before production use commission independent review of type and range invariants, circuit constraints, disclosure policy, proof binding, wallet integration, parser resource limits and release provenance.
- The wallet SDK uses the calling wallet’s synchronized testnet state. The caller must keep the resulting PCZT private and require explicit approval in a trusted signing wallet. An in-memory Sapling test checks unsigned construction and receipt matching. Live testnet signing, broadcast and settlement have not been tested. Mainnet support is limited to creating a public ZIP 321 request. The SDK has no mainnet signing or key custody.
- Checksums detect corruption. They do not authenticate a publisher. Published 0.3.1 files are unsigned. For signed manifests, verify the signature and independently trusted signer fingerprint before using the hashes. See INSTALL.md. Verify the provenance of software and packages before installing.

## Application decisions

Use `verify-policy` with trusted expected values for a version 4 proof. Treat any error or mismatch as rejection. A standalone proof check only reports mathematical validity and the claimed answer. A policy match cannot establish a real expense. The optional signed receipt binds the issuer to the proof, testnet request and challenge. Pin the issuer key independently and track challenge expiry and single use in the application. A trusted issuer must validate the records before proving. Wallet authorization is separate.

The compiler flags some arithmetic disclosures and inputs unused by the result or assertions. These are heuristics. A quotient can narrow down the dividend. A public cap or result may disclose the exact cost. Keep secrets out of program text and comments.

## Reproducible checks

The [technical review guide](https://github.com/ZKOrchid/zkOrchid/blob/main/docs/review.md) separates application proof checks, wallet receipt checks and public transaction checks. The mainnet lookup is opt-in. The service sees the caller's IP address and the public block and transaction requested. The report signature authenticates the project's statements only to readers who already trust its signing key.

Run cargo test --release --locked and cargo clippy --all-targets --locked -- -D warnings. Run the CLI, JS and Python smoke checks in README.md. Run cargo audit on Cargo.lock and separately on sdk/wallet/Cargo.lock. The 0.3.0 local RustSec check found no advisories for the CLI lockfile. The wallet lockfile has two findings.

- [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) affects libsqlite3-sys 0.35.0, pulled in only by the wallet test harness through zcash_client_sqlite 0.24. The test uses fresh in-memory databases and never opens external database or WAL files. Do not use that test dependency to load wallet files. Recheck when a compatible stable backend supports a patched SQLite.
- [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) flags chrono as unmaintained. Neither chrono nor libsqlite3-sys appeared in the native wallet’s normal dependency tree. Check the dependency tree again when integrating a wallet backend, enabling features or changing targets.
