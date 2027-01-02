#!/usr/bin/env bash
# Make site/play/luau.wasm, the machine that runs Lua scripts in the browser, from crates/cc_lua.
# It is checked in. It has to be made anew when crates/cc_lua/src (without page.rs) or mlua changes, and not when
# a function of ctx does: the game tells the machine which there are.
# Needs: rustup target add wasm32-unknown-emscripten, and emcc on the PATH. Rust's own library for that target
# is built with the emscripten of its day; 6.0.3 goes with Rust 1.97.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v emcc > /dev/null || { echo "tools/build_luau.sh needs emcc: https://emscripten.org/docs/getting_started/downloads.html"; exit 1; }
target_dir="${CC_LUAU_TARGET_DIR:-$PWD/target/luau}"

link=(-fwasm-exceptions -sSTANDALONE_WASM --no-entry -sERROR_ON_UNDEFINED_SYMBOLS=0
  -sEXPORTED_FUNCTIONS=_luau_run,_luau_room
  # Deeply nested scripts need the stack. The memory is more than a script may hold (MOST_MEMORY), for copies.
  -sSTACK_SIZE=2MB -sINITIAL_MEMORY=6MB -sALLOW_MEMORY_GROWTH -sMAXIMUM_MEMORY=128MB)
flags=("--remap-path-prefix=$PWD=." "--remap-path-prefix=$HOME=~")
for flag in "${link[@]}"; do flags+=("-Clink-arg=$flag"); done
printf -v CARGO_ENCODED_RUSTFLAGS '%s\x1f' "${flags[@]}"
export CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS%$'\x1f'}" CXXFLAGS_wasm32_unknown_emscripten=-fwasm-exceptions

cargo build -p cc_lua --bin luau --target wasm32-unknown-emscripten --profile luau --target-dir "$target_dir"
cp "$target_dir/wasm32-unknown-emscripten/luau/luau.wasm" site/play/luau.wasm
chmod 644 site/play/luau.wasm
ls -l site/play/luau.wasm
