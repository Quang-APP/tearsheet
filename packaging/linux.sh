#!/bin/sh
# Builds the Linux package: dist/tearsheet-VERSION-linux-x86_64.tar.gz
# With a second package that also holds the search model when its file is named:
#   MODEL=/path/to/tearsheet-model-1.bin packaging/linux.sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
n="tearsheet-$v-linux-x86_64"
rm -rf "dist/$n"; mkdir -p "dist/$n"
cp target/release/tearsheet packaging/install.sh packaging/tearsheet.desktop LICENSES.txt "dist/$n/"
cp assets/icon.svg "dist/$n/tearsheet.svg"
if [ -n "${MODEL:-}" ]; then
    cp "$MODEL" "dist/$n/tearsheet-model-1.bin"
    tar -C dist -cf - "$n" | gzip -1 >"dist/$n-full.tar.gz"
    rm "dist/$n/tearsheet-model-1.bin"
fi
tar -C dist -czf "dist/$n.tar.gz" "$n"
ls -l "dist/$n"*.tar.gz
