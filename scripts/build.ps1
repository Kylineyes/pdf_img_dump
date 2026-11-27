$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$env:CARGO_TARGET_DIR = Join-Path $root "target"
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
cargo build --release
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$bin = "pdf-img-dump"
if (Test-Path (Join-Path $root "target/release/pdf-img-dump.exe")) { $bin = "pdf-img-dump.exe" }
Copy-Item (Join-Path $root "target/release/$bin") (Join-Path $dist $bin) -Force
Write-Host "产物已复制到 dist/$bin"
cargo clean
Write-Host "已清理 target 中间产物"

