# zkOrchid for VS Code

Write `.zko` programs with local diagnostics, completion, formatting, navigation, semantic highlighting and rename support.

## Install

1. Download the CLI for your system and the VSIX from [zkOrchid releases](https://github.com/ZKOrchid/zkOrchid/releases).
2. Verify both files against the release checksums. Install the CLI and run `zkorchid --version`.
3. In VS Code, use **Extensions → Install from VSIX…** and choose the downloaded file.
4. Open a `.zko` source file. If the executable is outside PATH, set `zkorchid.serverPath` to its full path in your user settings.

The extension runs `zkorchid lsp` over standard input and output. Source stays on the local machine. Navigation is document-local and workspace symbol search covers open files.

## Try it

```text
private price: u16;
private quantity: u8;
public minimum: u32;

assert(quantity > 0);
reveal price * quantity >= minimum;
```

Hover over a variable to inspect its type. Rename it to update its references within the current document.
