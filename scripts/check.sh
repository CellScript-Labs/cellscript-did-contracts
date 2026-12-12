#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR DID_RESEARCH
./scripts/prepare.sh --node
cargo fmt --check
rustfmt +1.97.1 --edition 2021 --check scripts/capture.rs
cargo run --locked
cmp target/compiler.json docs/compiler.json
./scripts/upstream.sh
cargo run --locked --example profile >target/profile.txt
head -n3 target/profile.txt >target/local.env
cmp target/local.env scripts/local.env
cargo test --locked --tests -- --test-threads=1
