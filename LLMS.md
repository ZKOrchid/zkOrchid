# zkOrchid

> zkOrchid 0.3.0 is an experimental domain-specific language for Zcash applications. Compile private logic, generate independently verifiable Halo 2 proofs, or prepare a shielded testnet payment request.

Use the local CLI for agent workflows. Run `zkorchid --version` first. Use a fresh working directory. Read the specification and review the program before proving. Keep private inputs off the command line, out of source and comments, logs, chat and network requests. Proofs disclose the source, public inputs and result. Small input ranges may leak private values.

For a first run in a POSIX shell, use the public values below.

```sh
zkorchid new checkout
cd checkout
zkorchid check main.zko
zkorchid test main.zko tests.json
zkorchid build main.zko > checkout.zkoc
echo '{"price":17,"count":23,"minimum":391}' | zkorchid prove checkout.zkoc > proof.json
zkorchid verify proof.json main.zko
```

Stop on any nonzero exit. Require `valid` to be true. Separately require `public` to equal `{"minimum":391}` and `result` to equal 1 in proof.json. A valid proof can have result 0. Pin an independently reviewed source file. Generate version 4 proofs for new work. Reject unversioned proofs. Never infer identity, balance, payment or settlement from a proof.

## Start here

- [Downloads and setup](/downloads) — CLI for Linux x64, Windows x64 and Apple Silicon, VSIX, SDKs and complete source.
- [Verification](/verification) — check SHA-256 before installation and review proof verification. Builds are unsigned.
- [Language specification](/spec) — grammar, types, evaluation and disclosure rules.
- [CLI reference](/docs#cli) — JSON stdin, commands and file formats. Use .zko for source and .zkoc for compiled programs.
- [Security scope](/security) — unaudited software, data handling and test limits.

## Integration

- [SDK guide](/sdk) — JavaScript, TypeScript, Python and the Rust testnet wallet adapter.
- [Read-only registry](/registry) — bundled modules in JSON. Review source before importing.
- [Threshold program](/threshold.zko) — private inputs and a public threshold.
- [Basket program](/basket.zko) — structured inputs and constraints.
- [Invoice program](/invoice.zko) — pass a shielded-only testnet recipient to the invoice command through JSON stdin.
- [Wallet scope](/tools#wallet) — ZIP 321 requests and unsigned PCZTs. Keep wallet material and PCZTs private. Never request spending credentials. zkOrchid cannot sign, broadcast or enforce on-chain contracts.
