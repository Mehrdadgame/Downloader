#!/usr/bin/env bash
set -euo pipefail

# Builds a Universal (arm64 + x86_64) Rust static library and LinkHarbor.app when
# both Rust targets are installed via rustup (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`).
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

echo "Building arm64 + x86_64 Rust static libraries..."
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --release --target aarch64-apple-darwin --manifest-path "$ROOT_DIR/rust-core/Cargo.toml"
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --release --target x86_64-apple-darwin --manifest-path "$ROOT_DIR/rust-core/Cargo.toml"

mkdir -p "$ROOT_DIR/rust-core/target/universal/release"
lipo -create \
  "$ROOT_DIR/rust-core/target/aarch64-apple-darwin/release/liblinkharbor_core.a" \
  "$ROOT_DIR/rust-core/target/x86_64-apple-darwin/release/liblinkharbor_core.a" \
  -output "$ROOT_DIR/rust-core/target/universal/release/liblinkharbor_core.a"

echo "Universal staticlib created at rust-core/target/universal/release/liblinkharbor_core.a"
