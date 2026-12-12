#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR TARGET_CFLAGS CFLAGS_riscv64imac_unknown_none_elf CC_riscv64imac_unknown_none_elf AR_riscv64imac_unknown_none_elf
unset CONFIG_CELL_TYPE_ID SUPER_CODE_HASH SUPER_ARGS
./scripts/zig.sh
root=$PWD
mkdir -p target/reference
stage=$(mktemp -d "$root/target/did.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
mkdir "$stage"/{source,home,profiles}
git -C .deps/upstream archive "$(cat upstream.rev)" | tar -xf - -C "$stage/source"
cmp docs/LICENSE.upstream "$stage/source/LICENSE"
# A recent Cargo fetches the exact dependency graph for both older toolchains.
cargo +1.97.1 vendor --locked --versioned-dirs --manifest-path "$stage/source/Cargo.toml" "$stage/vendor" > "$stage/home/config.toml"
export CARGO_HOME="$stage/home"
export ZIG_GLOBAL_CACHE_DIR="$root/target/zig-cache"
export TARGET_CC="$root/scripts/riscv-clang" TARGET_AR="$root/scripts/riscv-llvm-ar"
export TARGET_CFLAGS="-I$stage/vendor/ckb-std-0.15.3/c/ckb-c-stdlib/libc -D__SHARED_LIBRARY__"
flags="-Z pre-link-arg=-zseparate-code -Z pre-link-arg=-zseparate-loadable-segments -C link-arg=-s"
flags+=" --remap-path-prefix=$stage/vendor=/vendor --remap-path-prefix=$stage/source=/upstream"
target=riscv64imac-unknown-none-elf
cd "$stage/source"
mkdir -p build/{release,debug}
build_guest() {
  local dir=$stage/$1 prefix=$2
  CARGO_TARGET_DIR="$dir" RUSTFLAGS="$flags" cargo +nightly-2023-12-04 build --locked --offline       --release --no-default-features --features dev --target "$target" -p apply-register-cell-type -p config-cell-type
  for name in apply-register-cell-type config-cell-type; do
    cp "$dir/$target/release/$name" "$root/target/reference/$prefix$name"
  done
}
cp .env.dev .env
build_guest reference ''
cp "$root/target/reference/"{apply-register-cell-type,config-cell-type} build/release/
cp "$root/target/artifacts/interoperable.elf" build/debug/apply-register-cell-type
cp build/release/config-cell-type build/debug/
export CARGO_TARGET_DIR="$stage/host"
for slot in release debug; do
  log="$root/target/upstream-$slot.log"
  BINARY_VERSION="$slot" cargo +1.74.0 test --locked --offline -p tests --lib apply_register_cell_type::       -- --test-threads=1 --nocapture | tee "$log"
  grep -Fq 'test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 548 filtered out' "$log"
  grep -Fq "/build/$slot/apply-register-cell-type" "$log"
  grep '^test apply_register_cell_type::' "$log" | cut -d' ' -f2 > "$root/target/upstream-$slot.txt"
  cmp "$root/docs/upstream.txt" "$root/target/upstream-$slot.txt"
done
# Only after both unchanged test runs, export fixtures from the upstream
# template generator via a separate test in this disposable copy.
cat "$root/scripts/capture.rs" >> tests/src/apply_register_cell_type/mod.rs
CAPTURE_DIR="$stage/profiles" cargo +1.74.0 test --locked --offline -p tests --lib apply_register_cell_type::dump_profiles -- --exact
jq -s '{main:.[0].cell_deps[5].tmp_data,schedule:.[0].cell_deps[6].tmp_data,apply:.[0].witnesses[0],refund:.[1].witnesses[0],config:.[2].witnesses[0],pre:.[3].witnesses[0]}'     "$stage/profiles/"{apply_register,refund_apply,config,pre_register}.json >"$root/target/profiles.json"
cmp "$root/target/profiles.json" "$root/docs/profiles.json"
# The dev fixtures use padded filenames. A real deployment instead derives the
# Config code identity from the first funding input and its output index.
grep -vE '^(CONFIG_CELL_TYPE_ID|SUPER_CODE_HASH|SUPER_ARGS)=' .env.dev > .env
printf '\n' >> .env
cat "$root/scripts/local.env" >> .env
build_guest integration live-
cd "$root"
sha256sum --check docs/reference.sha256
