# zkOrchid

> zkOrchid 0.4.0-dev is a domain-specific language for Zcash applications. Compile private logic, generate independently verifiable Halo 2 proofs, or prepare a shielded Zcash payment request.

Use the local CLI for agent workflows. Run `zkorchid --version` first. Use a fresh working directory. Read the specification and review the program before proving. Keep private inputs off the command line, out of source and comments, logs, chat and network requests. Proofs disclose the source, public inputs and result. Small input ranges may leak private values.

For a first run in a POSIX shell, use the public values below.

```sh
zkorchid new checkout
cd checkout
zkorchid check main.zko
zkorchid test main.zko tests.json
zkorchid build main.zko > checkout.zkoc
echo '{"price":17,"count":23,"minimum":391}' | zkorchid prove checkout.zkoc > proof.json
echo '{"public":{"minimum":391},"result":1}' > policy.json
zkorchid verify-policy proof.json main.zko policy.json
```

Stop on any nonzero exit. Require `accepted` to be true. Supply your own expected source and policy. The published 0.3.1 CLI only has `verify` and requires separate checks of the public values and result. A valid proof can have result 0. Pin an independently reviewed source file. Generate version 4 proofs for new work. Reject unversioned proofs.

## Start here

- [Downloads and setup](/downloads) — CLI for Linux x64, Windows x64 and Apple Silicon, VSIX, SDKs and complete source.
- [Verification](/verification) — check SHA-256 before installation and review proof verification. The 0.3.1 downloads are unsigned.
- [Confirmed mainnet self-payment](/mainnet) with [invoice source](/mainnet.zko), [report](/mainnet.json) and [signature](/mainnet.json.sig). The 0.4.0-dev CLI created the request. A separate wallet signed, submitted and checked receipt of 0.005 ZEC. The chain shows inclusion. Only the wallet verified the shielded amount and recipient.
- [Language specification](/spec) — grammar, types, evaluation and disclosure rules.
- [CLI reference](/docs#cli) — JSON stdin, commands and file formats. Use .zko for source and .zkoc for compiled programs.
- [Security scope](/security) — data handling, trust boundaries and test coverage.

## Integration

- [SDK guide](/sdk) — JavaScript, TypeScript, Python and the Rust testnet wallet adapter.
- [Read-only registry](/registry) — bundled modules in JSON. Review source before importing.
- [Threshold program](/threshold.zko) — private inputs and a public threshold.
- [Basket program](/basket.zko) — structured inputs and constraints.
- [Expense program](/split.zko) computes capped shares using integer division. See [expense tests](/split.json) for rejection cases.
- [Invoice program](/invoice.zko) — pass a shielded-only testnet recipient to the invoice command through JSON stdin. The separate invoice-mainnet command requires invoice mainnet and a shielded-only mainnet address. Request generation never spends ZEC.
- [Wallet scope](/tools#wallet) — ZIP 321 requests and unsigned PCZTs. Keep wallet material and PCZTs private. Never request spending credentials. zkOrchid cannot sign, broadcast or enforce on-chain contracts.
