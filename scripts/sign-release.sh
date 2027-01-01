#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
cd "dist/$version"
case "${1:-}" in
  /*) key=$1 ;;
  *) echo "Usage: sh scripts/sign-release.sh ABSOLUTE_PATH_TO_SIGNING_KEY" >&2; exit 2 ;;
esac
fingerprint='SHA256:6oM1I9gzYxRnlZJthScca0ybYiLaBqfn4fqQqEO51yg'
test "$(ssh-keygen -lf "$key.pub" -E sha256 | awk '{print $2}')" = "$fingerprint"
test "$(wc -l < SHA256SUMS)" -eq 6
shasum -a 256 --strict -c SHA256SUMS
signature=$(mktemp ./SHA256SUMS.sig.XXXXXX)
trap 'rm -f "$signature"' EXIT
ssh-keygen -Y sign -n zkorchid-release -f "$key" < SHA256SUMS > "$signature"
signer=$(ssh-keygen -Y check-novalidate -n zkorchid-release -s "$signature" < SHA256SUMS)
test "$signer" = "Good \"zkorchid-release\" signature with ED25519 key $fingerprint"
mv "$signature" SHA256SUMS.sig
echo "$signer"
