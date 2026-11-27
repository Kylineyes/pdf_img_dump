#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export CARGO_TARGET_DIR="$root/target"
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
cargo build --release
mkdir -p "$root/dist"
cp "$root/target/release/pdf-img-dump" "$root/dist/pdf-img-dump"
echo "产物已复制到 dist/pdf-img-dump"
cargo clean
echo "已清理 target 中间产物"

