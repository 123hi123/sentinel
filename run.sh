#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/back"

if ! command -v cargo &>/dev/null; then
    echo "錯誤: 找不到 cargo，請先安裝 Rust toolchain (https://rustup.rs)" >&2
    exit 1
fi

echo "正在編譯並啟動 Sentinel..."
cargo run --release
