#!/bin/bash
# Cross-compiles for the RG40XX H and fills dist/ with what goes on the device.
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=aarch64-unknown-linux-musl
rustup target add $TARGET
cargo build --release --locked --target $TARGET
mkdir -p dist/supershooter
cp device/Supershooter.sh dist/
cp target/$TARGET/release/supershooter dist/supershooter/
chmod +x dist/Supershooter.sh dist/supershooter/supershooter
echo "Built dist/:"
ls -lh dist/Supershooter.sh dist/supershooter/supershooter
