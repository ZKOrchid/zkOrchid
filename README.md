<p align="center">
  <a href="https://zkorchid.com"><img src="docs/banner.png" alt="zkOrchid · Write private logic. Generate proofs anyone can verify." width="100%"></a>
</p>

<p align="center">
  <a href="https://zkorchid.com/playground"><strong>Open playground</strong></a> &nbsp; · &nbsp;
  <a href="#install"><strong>Downloads</strong></a> &nbsp; · &nbsp;
  <a href="#your-first-proof"><strong>First proof</strong></a> &nbsp; · &nbsp;
  <a href="SPEC.md"><strong>Language spec</strong></a> &nbsp; · &nbsp;
  <a href="docs/review.md"><strong>Technical review</strong></a> &nbsp; · &nbsp;
  <a href="sdk/README.md"><strong>SDKs</strong></a> &nbsp; · &nbsp;
  <a href="#contributing"><strong>Contribute</strong></a>
</p>

**zkOrchid is a domain-specific language for private computation and shielded Zcash payment requests.** Write a rule in a `.zko` file, mark which inputs stay private and choose exactly what the program reveals. Generate a Halo 2 proof in your browser or from the CLI. Someone else can check the result with a copy of the program.

The source tree targets **0.4.0-dev**. The published binaries and SDKs below are **0.3.1**. Build from source for the new language operators, policy checks and signed receipts.

## Check a Zcash mainnet payment

We used [this invoice](examples/mainnet.zko) to request **0.005 ZEC** between two shielded addresses in the same wallet. A separate wallet signed and submitted the [transaction](https://zecblock.com/tx/70f708ddd5a909f4e85fbf9a2bfc10d37e24bd70bab3c5a4b8d0e92a72619ebf). Zcash included it in [block 3,738,104](https://zecblock.com/block/3738104). The receiving wallet checked the amount and address privately.

From a source checkout, run the read-only check with Rust, curl and OpenSSH. It contacts the Zcash Foundation’s public lightwalletd service. It needs no wallet or keys.

```sh
cargo test --locked --manifest-path sdk/wallet/Cargo.toml --test mainnet -- --include-ignored --nocapture
```

The check verifies the project signature, compiles the invoice, compares the transaction with the block returned by the service, recomputes the transaction ID and fee, and verifies the Ironwood bundle proof. It cannot recover the shielded amount. [Read the signed report](https://zkorchid.com/mainnet) or [review the checks and trust assumptions](docs/review.md).

## Prove a minimum without sharing the total

Suppose an application asks whether a purchase meets a minimum. The buyer knows the price and quantity. The application only needs a yes or no.

<a href="https://zkorchid.com/playground?program=threshold"><img src="docs/diagrams/01-disclosure.svg" width="100%" alt="With private inputs 17 and 23, product.zko reveals 391. threshold.zko reveals only that the public minimum of 350 is met."></a>

**[Try the threshold program](https://zkorchid.com/playground?program=threshold)**

1. Choose **Run code**. The playground starts with the minimum at `391`, exactly the total of 17 × 23. The program reveals `1`.
2. Increase the minimum to `392` and run again. The answer becomes `0`.
3. Choose **Generate proof**, then **Inspect &amp; verify**. Review the public values and select **Verify proof**.
4. Change only the public result to `1` and verify again. The original proof fails that check.

A valid proof of `0` means the rule evaluated to false. An application that requires the minimum to be met must check both proof validity and a result of `1`. These inputs are supplied by the prover. Establishing that a purchase actually happened requires an independent record.

## Explore the language

| Open an example | What the program reveals | Language features |
| --- | --- | --- |
| [`threshold.zko`](https://zkorchid.com/playground?program=threshold) | Whether price × count meets a minimum | Functions, assertions, unsigned integers |
| [`basket.zko`](https://zkorchid.com/playground?program=basket) | Whether three amounts meet a minimum, when the basket is in the `Ready` state | Arrays, loops, structs, enums, imports |
| [`split.zko`](examples/split.zko) | A capped share of three private costs in zatoshis | Constants, division, remainder, assertions |
| [`product.zko`](https://zkorchid.com/playground?program=product) | The exact product of two private numbers | Arithmetic and disclosure |
| [`clamp.zko`](https://zkorchid.com/playground?program=clamp) | The smaller of a private amount and a public limit | Bounds and exhaustive testing |
| [`limits.zko`](https://zkorchid.com/playground?program=limits) | Whether a private age falls inside an inclusive range | Boolean expressions and comparisons |

Use **New file** to write your own rule. The editor derives the input fields from your declarations. Run tests against expected answers, inspect the circuit or download the program for use with the CLI. [Read the playground guide](https://zkorchid.com/docs#playground) or [browse all six diagrams](docs/diagrams).

## Install

Download [**zkOrchid v0.3.1**](https://github.com/ZKOrchid/zkOrchid/releases/tag/v0.3.1). Compare your file with [SHA256SUMS](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/SHA256SUMS) before extracting it. The [installation guide](INSTALL.md) covers each platform.

| Platform | Download | Included |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-windows-x64.zip) | CLI, runtime DLL and PowerShell installer · cross-compiled |
| Linux x64 | [TAR.GZ](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-linux-x64.tar.gz) | Static CLI and shell installer |
| macOS Apple Silicon | [TAR.GZ](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-macos-arm64.tar.gz) | Native CLI and shell installer |
| VS Code | [VSIX](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-0.3.1.vsix) | [Language support](editors/vscode/README.md) for `.zko` files |
| Developer SDKs | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-sdk.zip) | JavaScript, TypeScript, Python and Rust |
| Complete source | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/zkorchid-source.zip) | Compiler, web app, editor, SDKs, examples and tests |

Run `zkorchid` without arguments to start the local server, then visit `http://127.0.0.1:7341/playground`. The [hosted playground](https://zkorchid.com/playground) includes the latest editor updates. Desktop archives contain the web interface from their release.

## Your first proof

Can a private price and quantity meet a public minimum? The [threshold program](examples/threshold.zko) reveals the answer as a single bit.

```text
private price: u16;
private count: u8;
public minimum: u32;

assert(count > 0);
let amount = price * count;
reveal amount >= minimum;
```

In a fresh directory, use the CLI to create a project and test the same rule. The generated program puts the multiplication in a reusable function.

```sh
zkorchid new checkout
cd checkout
zkorchid check main.zko
zkorchid test main.zko tests.json
zkorchid build main.zko > checkout.zkoc
echo '{"price":17,"count":23,"minimum":391}' | zkorchid prove checkout.zkoc > proof.json
zkorchid verify proof.json main.zko
```

The last command checks the proof. A valid proof can carry a result of zero. In 0.4, it also prints the claimed public fields and result. When your application requires a specific statement, supply your own program and policy.

```sh
echo '{"public":{"minimum":391},"result":1}' > policy.json
zkorchid verify-policy proof.json main.zko policy.json
```

Require exit status zero and `{"accepted":true}`. The check rejects a different program, a missing or extra public field, an unexpected answer or an invalid proof. Never take your expected policy or program from the person sending you the proof.

The proof file includes the program and its comments, the public inputs, the result and the proof. Keep sensitive values out of source and shell history. Small domains or revealing outputs can still expose private information.

## Split an expense in zatoshis

The [expense program](examples/split.zko) divides 1,000,001 zatoshis among four people. Each share rounds down to 250,000 zatoshis. One zatoshi stays with the original payer as an unreimbursed cost. A public cap limits each request. Someone who knows the share and group size may infer a narrow range for the total.

From the source checkout with the 0.4 CLI on your PATH, run the four cases, then prove the first one.

```sh
zkorchid test examples/split.zko examples/split.json
echo '{"costs[0]":250000,"costs[1]":500000,"costs[2]":250001,"people":4,"cap":300000}' | zkorchid prove examples/split.zko > share.json
zkorchid verify-policy share.json examples/split.zko examples/split-policy.json
```

For an issuer that owns the expense records, the [signed receipt workflow](sdk/README.md#signed-expense-receipts) ties the proof to a testnet payment request and a fresh challenge. The verifier supplies the issuer's trusted public key. Wallet approval remains separate.

## Build a shielded payment request

```text
invoice testnet {
    recipient: ShieldedAddress;
    pay recipient 0.25 ZEC;
}
```

Use [**Invoice** in the playground](https://zkorchid.com/playground?view=invoice) with a shielded-only testnet recipient to generate a [ZIP 321](https://zips.z.cash/zip-0321) request. The request shows its amount and destination. Check both in your wallet. The [Rust SDK](sdk/README.md#rust-wallet-adapter) can also prepare an unsigned PCZT from a synchronized wallet. The wallet controls approval, signing and broadcast.

In the 0.4 build, the playground starts on testnet. Selecting **Mainnet** clears the amount and recipient. Enter both again for a real ZEC request. The CLI requires both `invoice mainnet` in the file and `zkorchid invoice-mainnet FILE`. The wallet adapter and issuer receipt flow stay on testnet. No command signs or broadcasts a payment.

## Inside the toolchain

The CLI and browser share one Rust compiler. The playground runs the WebAssembly runtime in a worker on your device. The CLI can independently verify a proof created in that worker.

| Stage | What happens | Implementation |
| --- | --- | --- |
| Compile | Check types and bounds, expand functions and bounded loops, and lower expressions to circuit instructions. | [Language](src/lang.rs) |
| Inspect | Follow the instructions behind a result and compare estimated row costs by operation. | [Playground](web/lab.js) |
| Prove | Evaluate the private inputs, construct a witness and bind the program source to the Halo 2 transcript. | [Prover](src/proof.rs) |
| Verify | Reconstruct the circuit, check the proof against public values and compare the source with the expected file. | [Runtime](src/lib.rs) · [CLI](src/cli.rs) |

<details>
<summary><strong>Which files can I share?</strong></summary>

| File | Contents |
| --- | --- |
| `.zko` | Editable source, including comments. Keep secrets out of the program text. |
| `.zkoc` | Compiled program with readable source and instructions. The loader checks the instructions by recompiling. |
| `.wasm` | Standalone evaluator. Use the [full SDK](sdk/README.md) for proving and verification. |
| Proof JSON | Version, source, public inputs, public result and Base64 proof bytes. |
| Test cases JSON | Input values, **including private inputs**, and the expected results. Keep this file local when working with sensitive values. |

The verifier should use a trusted copy of the program. Compare the public fields and result with the claim your application expects. See the [proof format](SPEC.md), [verification guide](https://zkorchid.com/verification#proofs) and [security scope](SECURITY.md).

</details>

## License

The zkOrchid code is available under the [MIT License](LICENSE). You can fork it, modify it, distribute it and build commercial products on it. Keep the copyright and permission notice with copies and substantial portions. Third party components retain their respective licenses.

## Contributing

The compiler, website, language server and SDKs live in this repository. Fork the repository, create a branch for one focused change and open a pull request against `main` for review. Include the problem, the behavior you changed and a way to reproduce your checks.

- **Language and proofs** · Include a small program and test cases covering both sides of the rule. Run `cargo test --release --locked`.
- **Playground** · Include before and after screenshots and check keyboard navigation and narrow screens. Follow the [build guide](DEVELOPMENT.md) when updating the browser runtime.
- **Wallet integrations** · Run the [wallet adapter tests](sdk/README.md#rust-wallet-adapter) and describe what was checked offline.

[Development guide](DEVELOPMENT.md) &nbsp; · &nbsp; [Editor extension](editors/vscode/README.md) &nbsp; · &nbsp; [Path to native contracts](DEVELOPMENT.md#path-to-native-contracts) &nbsp; · &nbsp; [Security](SECURITY.md)

zkOrchid is an independent project for Zcash developers.
