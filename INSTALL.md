# Install zkOrchid

Use the archive and SHA256SUMS from the same build. Published builds are on the [release page](https://github.com/ZKOrchid/zkOrchid/releases). The published 0.3.1 files are unsigned. A matching checksum confirms that the bytes match the list. It cannot authenticate the publisher.

## Check a signed manifest

For builds with `SHA256SUMS.sig`, obtain the expected Ed25519 signer fingerprint independently. Use a trusted OpenSSH installation in a POSIX shell.

```sh
ssh-keygen -Y check-novalidate -n zkorchid-release -s SHA256SUMS.sig < SHA256SUMS
```

Stop unless the command succeeds and the entire printed fingerprint matches the one you independently trust. This command checks the signature but does not establish the signer's identity. A fingerprint in the download itself cannot establish trust. Check each archive below before extraction. This is a manifest signature, separate from operating system code signing.

## Check the archive

From your downloads folder run the command for your system. Compare all 64 hexadecimal characters with the entry for the same filename in SHA256SUMS. Stop if the values differ.

| System | Command |
| --- | --- |
| Linux x64 | `sha256sum zkorchid-linux-x64.tar.gz` |
| Apple Silicon | `shasum -a 256 zkorchid-macos-arm64.tar.gz` |
| Windows x64 | `Get-FileHash .\zkorchid-windows-x64.zip -Algorithm SHA256` |

To check the VSIX, SDKs or source archive, substitute its filename.

## Linux and macOS

Extract the archive into a fresh folder. In that folder run the following commands.

```sh
sh install.sh
export PATH="$HOME/.local/bin:$PATH"
zkorchid --version
```

The installer replaces any existing `~/.local/bin/zkorchid`. Add the directory to your shell profile for future sessions. If macOS requires a signed application, [build from source](https://github.com/ZKOrchid/zkOrchid/blob/main/DEVELOPMENT.md).

## Windows

The x64 build was cross-compiled. Native Windows execution and installation remain untested. Extract the complete ZIP, including `libunwind.dll`. In PowerShell, run the executable directly or install it for your account.

```powershell
.\install.ps1
& "$env:LOCALAPPDATA\zkOrchid\zkorchid.exe" --version
```

The installer replaces the program and its DLL in that directory. Add the directory to your user PATH if desired.

## Start the playground

Run `zkorchid` and visit [the local app](http://127.0.0.1:7341). The server runs until you stop it with Ctrl+C. Run `zkorchid --help` for offline commands.

For VS Code, choose **Extensions → Install from VSIX…** and select the downloaded extension. Set `zkorchid.serverPath` to the executable if it is outside PATH. Open a `.zko` file to activate the language server.
