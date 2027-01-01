# Developing zkOrchid

For a verification walkthrough, see [Review zkOrchid](docs/review.md). The wallet checks cover Sapling, Orchard and Ironwood in local blocks. The separate mainnet test reads an existing transaction without loading a wallet or spending funds.

## Start locally

Run `cargo run --release --locked` and open http://127.0.0.1:7341. The [language guide](http://127.0.0.1:7341/docs) is built into the binary. Run `cargo test --release --locked` for the compiler, circuit, invoice and editor tests.

For access on the tailnet, launch `cargo run --release --locked -- --tailscale` instead. This listens on loopback and the IPv4 address returned by Tailscale. The host must be awake and the process running. Access is subject to the tailnet policy. There is no separate login. The playground runs a WebAssembly worker on the client. It does not send the program or inputs back to the server. A compromised host could serve altered code. For sensitive inputs prefer an independently reviewed offline installation. The optional HTTP JSON endpoints execute on the host when explicitly invoked. No remote service is needed to compile.

## CLI

From the project root after building, try the following commands with non-sensitive inputs.

```sh
export PATH="$PWD/target/release:$PATH"
zkorchid check examples/threshold.zko
zkorchid test examples/threshold.zko examples/threshold.json
zkorchid check-all examples/clamp.zko
zkorchid build examples/threshold.zko > target/threshold.zkoc
echo '{"price":17,"count":23,"minimum":391}' | zkorchid prove target/threshold.zkoc > target/threshold-proof.json
zkorchid verify target/threshold-proof.json examples/threshold.zko
echo '{"public":{"minimum":391},"result":1}' > target/policy.json
zkorchid verify-policy target/threshold-proof.json examples/threshold.zko target/policy.json
zkorchid test examples/split.zko examples/split.json
```

Use `zkorchid new DIR` to scaffold a project, `zkorchid fmt FILE` to print formatted source, `zkorchid run FILE` to evaluate with JSON inputs on stdin, and `zkorchid lsp` for incremental updates, compiler diagnostics, navigation, rename, completion, highlighting and formatting. A compiled file contains readable source and the circuit instructions. The loader recompiles and checks the instructions before use. A failed verification exits nonzero.

## Build the toolchain

Read [the language specification](SPEC.md), [SDK notes](sdk/README.md) and [security scope](SECURITY.md). The bundled web interface is served on /, /playground, /docs, /tools, /packages, /downloads and /verification. The original /install route still works. /llms and /llms.txt provide a plain Markdown guide for coding agents. A machine-readable registry is served at /registry. To enable downloads, place the release files and SHA256SUMS in a downloads directory next to the executable.

The source archive includes the generated WebAssembly runtime. When changing the compiler, install the wasm32-unknown-unknown Rust target and wasm-bindgen CLI 0.2.130. Run `sh scripts/browser.sh` before rebuilding the native CLI. Test the wallet adapter separately with `cargo test --locked --manifest-path sdk/wallet/Cargo.toml`. Its in-memory integration test checks the recipient, amount and unsigned state of a Sapling payment, plus invalid-address and insufficient-funds errors. No live testnet transfer has been attempted.

The VS Code extension lives in editors/vscode. Create `dist/0.4.0-dev/` in the project root. Run `npm ci --ignore-scripts` and `npx --no-install vsce package --out ../../dist/0.4.0-dev/zkorchid-0.4.0.vsix` inside that directory for local packaging. Configure the machine-level setting zkorchid.serverPath. Navigation is lexical and document-local. The workspace symbol list covers open files. The server implements its advertised capabilities, with no claim of implementing every optional LSP feature.

Release assembly expects an Apple Silicon host binary, x64 musl Linux and x64 Windows gnullvm cross-target binaries, Python 3.11 or later, a VSIX in dist/0.4.0-dev and an LLVM-MinGW distribution containing the matching x64 libunwind.dll. With the targets and linkers configured, run `sh scripts/build-cross.sh` then `python3 scripts/package.py PATH_TO_LLVM_MINGW`. Extract dist/0.4.0-dev/zkorchid-sdk.zip to target/sdk-test before running `python3 scripts/smoke.py` and `node scripts/sdk-test.mjs`. Installers copy files in user space. Run `sh scripts/sign-release.sh ABSOLUTE_PATH_TO_SIGNING_KEY` on the release machine to verify the six hashes and sign SHA256SUMS using the dedicated OpenSSH release key stored outside the repository. Repackaging invalidates this signature. Follow [the verification steps](INSTALL.md#check-a-signed-manifest). To verify a downloaded file, open /verification and select it, or compare its SHA-256 digest with the entry for the same filename in SHA256SUMS. A match alone does not authenticate the publisher.

The [continuous integration workflow](.github/workflows/checks.yml) runs native tests on Linux, macOS and Windows. The Linux jobs also check the wallet, Python SDK and JavaScript SDK with both the bundled browser engine and a new build. The license in the VSIX must match the root LICENSE.

On pushes of version tags, the workflow builds native CLIs following the checks, requests GitHub build provenance and uploads those binaries as workflow artifacts. Verify the exact downloaded executable with `gh attestation verify ./zkorchid --repo ZKOrchid/zkOrchid` (use `zkorchid.exe` on Windows). Inspect the source revision and workflow. These attestations apply only to those runner-built executables. Local archives require their own verification.

## Trust boundary

New proofs use version 4. Versions 2 and 3 remain verifiable. All three versions bind the trimmed source text, public inputs and result. Source includes comments. Never put secrets in source. Compare the source with an expected file and check the claimed public inputs and result. Private inputs are omitted, but small input domains or revealing results can allow inference. Legacy arithmetic proofs bind only their circuit and result. There is no identity, payment, replay, balance or ownership attestation.

The language supports typed unsigned inputs, inlined functions, constants, comparisons, boolean logic, selection, immutable bindings and constraints. Exhaustive evaluation covers at most 16 total input bits and checks the interpreter. It does not prove compiler correctness.


## Path to native contracts

See the [escrow design and boundary cases](docs/escrow.md). The key requirement is that every validating node reject a spend that violates a contract even if the sender replaces the entire application. [Orchard](https://zips.z.cash/zip-0224) already specifies its own action circuit. A wallet check or a proof in a memo cannot add that consensus rule.

1. **Specify one spend condition first.** Define a shielded escrow release and timeout refund. Specify who may approve each path, which funds are locked and what is visible. Keep a general-purpose virtual machine optional.
2. **Define a consensus commitment.** Bind the permitted program or verifier, its version and the private state commitment to the locked value. Bind proofs to the network, authorized action, outputs and successor state. Preserve value conservation, authorization and nullifier checks. Reject stale or repeated transitions.
3. **Specify verification costs.** Choose a circuit family or versioned verifier, encode the public inputs canonically and bound proof size, verification time and state growth. Assess whether program identifiers or distinctive transaction shapes expose users.
4. **Build supporting infrastructure.** Nodes need deterministic validation and reorg handling. Wallets need encrypted state discovery, recovery, witness construction, local proving, fee estimates and a clear signing screen. Test that independent implementations agree on valid and invalid transactions, including bypass attempts, replay and refund boundaries.
5. **Seek network adoption.** Follow the [ZIP process](https://zips.z.cash/zip-0000) for consensus changes. Publish specifications and test vectors, obtain independent review and audits, trial on a development network and testnet, and coordinate an approved network upgrade. No activation is assumed.

A separate application verifier could enforce access to a service today. It would introduce its own availability and trust assumptions and could not independently lock ordinary shielded ZEC. The next practical milestone is testing wallet handoff and confirming a received testnet payment with explicit authorization.

## Export the website

Start the release server with the six release files and SHA256SUMS in a
`downloads` directory next to the executable. Run
`python3 scripts/export-site.py target/site` from the repository root.
Choose a new or empty destination. The exporter checks the local pages,
runtime and registry, then writes a static site and its Vercel configuration.

Only the export directory belongs on the web host. It contains the same browser
compiler and verifier as the desktop server. The six download links redirect
to the matching GitHub release. Keep the manifest in sync with those assets.
The native command API stays on the local server.

## Measure the browser engine in Node

After extracting the SDK into `target/sdk-test`, run `node scripts/benchmark.mjs` from the project root. Each workload records the first proof for its circuit, then five timed rounds in the same Wasm instance. Public parameters can already be loaded from a previous workload. The proof engine retains at most one set of compiled circuit keys per thread. Each proof uses fresh randomness and inputs. The verification timing is a warm policy check immediately after proving. The script checks each proof against the expected answer and reports the median time for proving and policy verification separately. It also reports estimated rows and decoded proof bytes. Run on an idle machine. Times describe that runtime and device only.
