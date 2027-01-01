"""Assemble release files from the builds created by build-cross.sh."""

import hashlib
import sys
import tarfile
import zipfile
from pathlib import Path

if len(sys.argv) != 2:
    sys.exit("Usage: python3 scripts/package.py PATH_TO_LLVM_MINGW")

root = Path(__file__).resolve().parents[1]
out = root / "dist"
out.mkdir(exist_ok=True)
llvm = Path(sys.argv[1])
vsix = out / "zkorchid-0.3.1.vsix"
artifacts = [vsix]
with zipfile.ZipFile(vsix) as extension:
    if extension.testzip() or "extension.vsixmanifest" not in extension.namelist():
        sys.exit("Invalid VSIX archive")


def checked(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Missing or symlinked release file: {path.name}")
    if bytes(Path.home()) in path.read_bytes():
        raise ValueError(f"Local path in {path.name}. Rebuild with scripts/build-cross.sh.")
    return path


def bundle(name, files):
    dest = out / f"zkorchid-{name}.zip"
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as archive:
        for file, path in files:
            archive.write(checked(file), path)
    with zipfile.ZipFile(dest) as archive:
        if archive.testzip() is not None:
            raise ValueError(f"Archive integrity check failed for {dest.name}")
    artifacts.append(dest)


for platform, build in [
    ("linux-x64", "x86_64-unknown-linux-musl/release"),
    ("macos-arm64", "release"),
]:
    path = out / f"zkorchid-{platform}.tar.gz"
    binary = root / "target" / build / "zkorchid"
    with tarfile.open(path, "w:gz") as archive:
        for file in [binary, root / "scripts/install.sh", root / "INSTALL.md"]:
            member = tarfile.TarInfo(file.name)
            member.mode = 0o644 if file.suffix == ".md" else 0o755
            member.size = checked(file).stat().st_size
            with file.open("rb") as data:
                archive.addfile(member, data)
    artifacts.append(path)

windows = [
    root / "target/x86_64-pc-windows-gnullvm/release/zkorchid.exe",
    root / "scripts/install.ps1",
    llvm / "x86_64-w64-mingw32/bin/libunwind.dll",
    llvm / "LICENSE.TXT",
    root / "INSTALL.md",
]
bundle("windows-x64", [(file, file.name) for file in windows])

# The Rust wallet has a relative library dependency and an offline test.
rust = [
    "Cargo.toml", "Cargo.lock", "src/lib.rs", "src/backend.rs", "src/lang.rs",
    "src/proof.rs", "src/tests.rs", "examples/*.zko", "examples/*.json",
    "tests/proofs/*.json", "packages/*.zko", "sdk/wallet/Cargo.toml",
    "sdk/wallet/Cargo.lock", "sdk/wallet/src/*.rs",
]
runtime = [
    "sdk/js/index.mjs", "sdk/js/index.d.mts", "sdk/js/package.json",
    "web/runtime/zkorchid.js", "web/runtime/zkorchid.d.ts",
    "web/runtime/zkorchid_bg.wasm", "web/runtime/zkorchid_bg.wasm.d.ts",
]
sdk = [(root / name, "js/" + Path(name).name) for name in runtime]
sdk += [
    (root / "sdk/python/zkorchid.py", "python/zkorchid.py"),
    (root / "sdk/README.md", "README.md"),
]
for pattern in rust:
    for file in sorted(root.glob(pattern)):
        sdk.append((file, Path("rust") / file.relative_to(root)))
bundle("sdk", sdk)

# Only distributable sources belong in the archive, even in a working checkout.
source = [
    *rust, *runtime, ".gitignore", "README.md", "INSTALL.md", "SPEC.md",
    "SECURITY.md", "DEVELOPMENT.md", "LLMS.md", "docs/banner.png", "docs/threshold.svg",
    "docs/diagrams/README.md", "docs/diagrams/*.svg", "src/*.rs",
    "tests/*.rs", "web/*.html", "web/*.css", "web/flowers/*.webp", "web/orchid.png", "web/zkorchid-share.jpg",
    "web/*.js", "scripts/*.sh", "scripts/*.ps1", "scripts/*.py", "scripts/*.mjs",
    "editors/vscode/*.json", "editors/vscode/*.js", "editors/vscode/README.md",
    "editors/vscode/orchid.png", "sdk/README.md", "sdk/python/zkorchid.py",
]
files = sorted({file for pattern in source for file in root.glob(pattern)})
bundle("source", [(file, Path("zkorchid") / file.relative_to(root)) for file in files])

with (out / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as manifest:
    for file in artifacts:
        digest = hashlib.sha256(file.read_bytes()).hexdigest()
        manifest.write(f"{digest}  {file.name}\n")
