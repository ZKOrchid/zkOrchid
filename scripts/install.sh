#!/bin/sh
set -eu
cd "$(dirname "$0")"
dir="${HOME}/.local/bin"
mkdir -p "$dir"
install -m 755 ./zkorchid "$dir/zkorchid"
"$dir/zkorchid" --version
