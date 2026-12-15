#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Rebuild the upstream dev suite and all native replacements from pinned sources.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
./scripts/prepare.sh
./scripts/zig.sh
node scripts/action-names.mjs
if [[ -z ${CELLC:-} ]]; then
  CARGO_TARGET_DIR="$root/target/compiler" cargo +1.97.1 build --locked --release \
    --manifest-path .deps/cellscript/Cargo.toml -p cellscript --bin cellc
  CELLC="$root/target/compiler/release/cellc"
fi
mkdir -p target/artifacts
stage=$(mktemp -d "$root/target/suite.XXXXXXXX")
printf 'Retaining build and VM logs in %s\n' "$stage"
mkdir "$stage"/{source,home,logs}
git -C .deps/upstream archive "$(cat upstream.rev)" | tar -xf - -C "$stage/source"
cmp docs/LICENSE.upstream "$stage/source/LICENSE"
cargo +1.97.1 vendor --locked --versioned-dirs --manifest-path "$stage/source/Cargo.toml" "$stage/vendor" > "$stage/home/config.toml"

function source_archive() {
  local repo=$1 rev=$2 name=$3 sum=$4
  local archive="$stage/$name.tar.gz"
  mkdir "$stage/$name"
  if [[ -n ${DID_ARCHIVES:-} && -f "$DID_ARCHIVES/$name.tar.gz" ]]; then
    cp "$DID_ARCHIVES/$name.tar.gz" "$archive"
  else
    curl --retry 10 --retry-delay 1 --retry-all-errors --fail --silent --show-error --location \
      "https://codeload.github.com/$repo/tar.gz/$rev" -o "$archive"
  fi
  echo "$sum  $archive" | sha256sum --check -
  tar -xzf "$archive" -C "$stage/$name" --strip-components=1
}
source_archive dotbitHQ/das-lock da5408b1ee894380b7e684f02eb13908878c520b lock \
  0390fe173821eb10f40c360cb309aa99245d7ff6819faac660e465d72e84bb3b
source_archive nervosnetwork/ckb-c-stdlib e7aae0fb7fe42dfb854b29a732b20d5f6e7db0eb ckb-c-stdlib \
  8cc9ad15bdffe1d08f16ce154c1993f09b5fbaceed4a9e331462a285bd196fba
source_archive nervosnetwork/secp256k1 3ffde18a060aaf4df5b81e7d88355f1e99874650 secp256k1 \
  895e2478885c588094a3d0ae2364f0965d44c0769491741034d4679ea0e4e929
source_archive dotbitHQ/libecc-riscv-optimized 6d5a9ebaa1a5eb8924e4f09eee4462606a7dd663 libecc-riscv-optimized \
  ff32f1a2578b6358600200eea7eb4e03c0ffb4ae8d5c25a8ded9ed278a9039a0

export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_OPT_LEVEL=1
export CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true
export CARGO_BUILD_JOBS=7 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR TARGET_CFLAGS CFLAGS_riscv64imac_unknown_none_elf CC_riscv64imac_unknown_none_elf AR_riscv64imac_unknown_none_elf CONFIG_CELL_TYPE_ID SUPER_CODE_HASH SUPER_ARGS
export CARGO_HOME="$stage/home" ZIG_GLOBAL_CACHE_DIR="$root/target/zig-cache"
export TARGET_CC="$root/scripts/riscv-clang" TARGET_AR="$root/scripts/riscv-llvm-ar"
export TARGET_CFLAGS="-I$stage/vendor/ckb-std-0.15.3/c/ckb-c-stdlib/libc -D__SHARED_LIBRARY__"
flags="-Z pre-link-arg=-zseparate-code -Z pre-link-arg=-zseparate-loadable-segments -C link-arg=-s"
flags+=" --remap-path-prefix=$stage/vendor=/vendor --remap-path-prefix=$stage/source=/upstream"
target=riscv64imac-unknown-none-elf
cd "$stage/source"
mkdir -p build/{release,debug}
cp .env.dev .env
# ckb-std supplies the C runtime, including the symbols used by ckb_smt.
cat > "$stage/cc" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
for arg in "$@"; do
 if [[ $arg == *ckb_smt.c ]]; then exec "$DID_CC" -DCKB_DECLARATION_ONLY "$@"; fi
done
exec "$DID_CC" "$@"
EOF
chmod +x "$stage/cc";export DID_CC="$TARGET_CC" TARGET_CC="$stage/cc"

for kind in bins examples; do
  opts=()
  for dir in contracts/*-cell-type; do
    if [[ $kind == bins && -f "$dir/src/main.rs" || $kind == examples && -d "$dir/examples" ]]; then opts+=(-p "$(basename "$dir")"); fi
  done
  CARGO_TARGET_DIR="$stage/reference" RUSTFLAGS="$flags" cargo +nightly-2023-12-04 build --locked --offline --release --no-default-features --features dev --target "$target" "--$kind" "${opts[@]}" >"$stage/logs/d-$kind.log" 2>&1 || { tail -16 "$stage/logs/d-$kind.log"|cut -c1-170; exit 1; }
done
cp "$stage/reference/$target/release/"{,examples/}*-cell-type build/release/
CARGO_TARGET_DIR="$stage/reference" RUSTFLAGS="$flags" cargo +nightly-2023-12-04 build --locked --offline --release --no-default-features --features dev --target "$target" -p always-success -p test-env -p playground >"$stage/logs/d-env.log" 2>&1 || { tail -9 "$stage/logs/d-env.log"; exit 1; }
cp "$stage/reference/$target/release/"{always-success,test-env,playground} build/release/

# Compile the original tests first. Keep the observer in a second binary.
function host() {
  CARGO_TARGET_DIR="$stage/host" cargo +1.74.0 test --locked --offline -p tests --lib --no-run \
    --message-format=json > "$stage/logs/host.jsonl"
  local binary
  binary=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="tests" and .executable!=null)|.executable' "$stage/logs/host.jsonl")
  test -x "$binary"
  cp "$binary" "$stage/$1"
}
host upstream
node "$root/scripts/deployment.mjs"
host paired
# Bind the public eip712-lib sources to this pinned public workspace.
cp -r "$stage/lock/eip712-lib" .
sed -i '/^members = \[$/a\    "eip712-lib",' Cargo.toml
sed -i '/^default = \[\]/a dev = ["das-core/dev"]' eip712-lib/Cargo.toml
CARGO_TARGET_DIR="$stage/reference" RUSTFLAGS="$flags" cargo +nightly-2023-12-04 build --offline --release --no-default-features --features dev --target "$target" -p eip712-lib >"$stage/logs/d-eip.log" 2>&1 || { tail -19 "$stage/logs/d-eip.log"|cut -c1-160; exit 1; }
cp "$stage/reference/$target/release/eip712-lib" build/release/
sha256sum build/release/eip712-lib

# Public test-only dynamic signature libraries. No host libc in the guests.
cd "$stage/lock"
for p in secp256k1 ckb-c-stdlib libecc-riscv-optimized; do cp -r "$stage/$p/." "deps/$p"; done
mkdir -p build/release
(cd deps/secp256k1;./autogen.sh && ./configure --enable-module-recovery --enable-experimental --with-bignum=no --with-asm=no --enable-endomorphism --enable-ecmult-static-precomputation && make -j4 src/ecmult_static_context.h src/ecmult_static_pre_context.h) >"$stage/logs/d-secp.log" 2>&1 || { tail -9 "$stage/logs/d-secp.log"; exit 1; }
cc=(clang --target=riscv64-unknown-elf -march=rv64imac -mabi=lp64 -D__SHARED_LIBRARY__ -Os -fPIC -fno-builtin -nostdinc -nostdlib -fvisibility=hidden -I. -Ideps/ckb-c-stdlib -Ideps/ckb-c-stdlib/libc -Ideps/ckb-c-stdlib/molecule -Ideps/secp256k1/src -Ideps/secp256k1 -fdata-sections -ffunction-sections)
for name in ckb_sign ckb_multi_sign eth_sign tron_sign doge_sign ed25519_sign; do
  "${cc[@]}" -c "c/$name.c" -o "build/$name.o" >"$stage/logs/d-$name.log" 2>&1 || { head -17 "$stage/logs/d-$name.log"; exit 1; }
  ld.lld -m elf64lriscv -shared --no-undefined --gc-sections -o "build/release/$name.so" "build/$name.o"
done
ecc=deps/libecc-riscv-optimized
make -C "$ecc" -j6 LIBECC_WITH_LL_U256_MONT=1 CC="clang --target=riscv64-unknown-elf -march=rv64imac -mabi=lp64" LD="ld.lld -m elf64lriscv" AR=llvm-ar RANLIB=llvm-ranlib CFLAGS="-ffreestanding -idirafter $PWD/deps/ckb-c-stdlib/libc -fPIC -O3 -fno-builtin -DUSER_NN_BIT_LEN=256 -D__unix__ -DWORDSIZE=64 -DWITH_STDLIB -DWITH_BLANK_EXTERNAL_DEPENDENCIES -DCKB_DECLARATION_ONLY -DWITH_LL_U256_MONT" > "$stage/logs/d-ecc.log" 2>&1 || { tail -9 "$stage/logs/d-ecc.log"|cut -c1-189; exit 1; }
for f in c/webauthn_sign.c "$ecc"/src/external_deps/{rand,print}.c; do
  "${cc[@]}" -D__unix__ -DUINT64_C\(x\)=x##ULL -DUINT32_C\(x\)=x##U -DWORDSIZE=64 -DWITH_STDLIB -DWITH_BLANK_EXTERNAL_DEPENDENCIES -I"$ecc/src" -I"$ecc/src/external_deps" -c "$f" -o "build/$(basename "$f" .c).o" > "$stage/logs/d-web.log" 2>&1 || { tail -14 "$stage/logs/d-web.log"; exit 1; }
done
ld.lld -m elf64lriscv --gc-sections -pie --dynamic-list=c/webauthn.syms --no-undefined -o build/release/webauthn_sign.so build/{webauthn_sign,rand,print}.o "$ecc"/build/{libarith,libec,libsign}.a
llvm-objcopy --strip-all build/release/webauthn_sign.so
cp build/release/*.so "$stage/source/build/release/"
sha256sum build/release/*.so

cd "$stage/source"
cp build/release/* build/debug/
node "$root/scripts/engines.mjs" "$root/.deps/upstream"
for name in reverse-record-root pre-account proposal sub-account account; do
  CARGO_TARGET_DIR="$stage/reference" RUSTFLAGS="$flags" cargo +nightly-2023-12-04 build \
    --locked --offline --release --no-default-features --features dev --target "$target" -p "$name-cell-type"
  cp "$stage/reference/$target/release/$name-cell-type" "build/debug/$name-engine"
done
cd "$root"
function translate() {
  "$CELLC" "$1" --entry-action "$2" --target riscv64-elf --target-profile ckb \
    --artifact-assurance independent -o "target/artifacts/$2.elf"
  cp "target/artifacts/$2.elf" "$stage/source/build/debug/$3-cell-type"
}
translate src/routes.cell config config
translate src/routes.cell balance balance
translate src/routes.cell reverse_record reverse-record
translate src/routes.cell apply_register apply-register
translate src/point.cell dpoint dpoint
translate src/keys.cell device_key_list device-key-list
translate src/name.cell did did
translate root/src/main.cell reverse_record_root reverse-record-root
translate src/income.cell income income
translate src/market.cell offer offer
translate src/market.cell account_sale account-sale
translate pre/src/main.cell pre_account pre-account
translate proposal/src/main.cell proposal proposal
translate sub/src/main.cell sub_account sub-account
translate acct/src/main.cell account account
cd "$stage/source/tests"
function execute() {
  local status=0
  BINARY_VERSION=$2 "$stage/$1" --test-threads=1 --nocapture > "$stage/logs/$1-$2.log" 2>&1 || status=$?
  if [[ $status != 0 && $status != 101 ]]; then exit "$status"; fi
  grep '^test result:' "$stage/logs/$1-$2.log"
}
execute upstream release
execute paired release
execute paired debug
cd "$root"
node scripts/results.mjs "$stage"
