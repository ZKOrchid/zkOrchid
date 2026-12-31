<p align="center">
  <img src="docs/banner.png" alt="zkOrchid — Write private logic. Generate proofs anyone can verify." width="100%">
</p>

<p align="center">
  <a href="https://zkorchid.com/playground"><strong>Playground</strong></a> &nbsp; · &nbsp;
  <a href="#install"><strong>Install</strong></a> &nbsp; · &nbsp;
  <a href="#your-first-proof"><strong>First proof</strong></a> &nbsp; · &nbsp;
  <a href="SPEC.md"><strong>Language</strong></a> &nbsp; · &nbsp;
  <a href="sdk/README.md"><strong>SDKs</strong></a> &nbsp; · &nbsp;
  <a href="SECURITY.md"><strong>Security</strong></a>
</p>

**zkOrchid** is a domain-specific language for building shielded Zcash applications. Write a rule in a `.zko` file, prove a result locally with Halo 2, and give someone else a proof they can check without receiving your private inputs.

The same toolchain creates shielded testnet payment requests. A separate Rust adapter prepares unsigned transactions for a wallet to review.

> [!IMPORTANT]
> Experimental and unaudited. Payment tools are for testnet only. An application proof cannot authorize a payment or establish a wallet balance.

## Install

Download [**zkOrchid v0.3.0**](https://github.com/ZKOrchid/zkOrchid/releases/tag/v0.3.0). Compare your file with [SHA256SUMS](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/SHA256SUMS) before extracting it. The [installation guide](INSTALL.md) covers each platform.

| Platform | Download | Included |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-windows-x64.zip) | CLI, runtime DLL and PowerShell installer · cross-compiled |
| Linux x64 | [TAR.GZ](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-linux-x64.tar.gz) | Static CLI and shell installer |
| macOS Apple Silicon | [TAR.GZ](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-macos-arm64.tar.gz) | Native CLI and shell installer |
| VS Code | [VSIX](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-0.3.0.vsix) | [Language support](editors/vscode/README.md) for `.zko` files |
| Developer SDKs | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-sdk.zip) | JavaScript, TypeScript, Python and Rust |
| Complete source | [ZIP](https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.0/zkorchid-source.zip) | Compiler, web app, editor, SDKs, examples and tests |

Run `zkorchid` without arguments to open the local server. Visit the [playground](http://127.0.0.1:7341/playground) or [documentation](http://127.0.0.1:7341/docs). The browser compiles and proves on your device.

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

The last command should print `{"valid":true}`. Check that the proof declares `{"minimum":391}` and result `1`. Raise the minimum to `392` and generate another proof. It still verifies, this time with result `0`.

**What’s shared** — The program, including comments, the public inputs, the result and the proof. Keep sensitive values out of source and shell history. Small domains or revealing outputs can still expose private information.

## Build a shielded payment request

```text
invoice testnet {
    recipient: ShieldedAddress;
    pay recipient 0.25 ZEC;
}
```

Use **Invoice** in the playground with a shielded-only testnet recipient to generate a [ZIP 321](https://zips.z.cash/zip-0321) request. The request shows its amount and destination. Check both in your wallet. The [Rust SDK](sdk/README.md#rust-wallet-adapter) can also prepare an unsigned PCZT from a synchronized wallet. The wallet controls approval, signing and broadcast.

## Explore the project

- [Language specification](SPEC.md) and [examples](examples) cover types, assertions, functions and disclosure.
- [SDK guide](sdk/README.md) shows how to prove and verify from your own application.
- [Development guide](DEVELOPMENT.md) covers builds, tests, packaging and the research path to native contracts.
- [Security scope](SECURITY.md) describes trust boundaries, known limitations and dependency findings.

zkOrchid is an independent project for Zcash developers.
