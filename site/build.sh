#!/usr/bin/env bash
# Build everything clawedcommand.com serves into dist/: the landing page, the
# game at /play/, and its art. Plain files, any web server will do.
#   site/build.sh          the real build (several minutes)
#   site/build.sh --fast   an unoptimized game for trying things out
# Needs: the wasm32-unknown-unknown target, wasm-bindgen (the version in
# Cargo.lock), and for the real build wasm-opt, brotli and pngquant.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
target_dir="${CC_WEB_TARGET_DIR:-$root/target}"
if [ "${1:-}" = "--fast" ]; then profile=dev out=debug; else profile=wasm-release out=wasm-release; fi

# What is missing is said now and not after minutes of compiling.
PATH="$PATH:$HOME/.cargo/bin"
wants() { command -v "$1" > /dev/null || { echo "site/build.sh needs $1. $2"; exit 1; }; }
version=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
wants wasm-bindgen "Get it with: cargo install wasm-bindgen-cli --version $version --locked"
[ "$(wasm-bindgen --version)" = "wasm-bindgen $version" ] || {
  echo "wasm-bindgen has to be $version: cargo install wasm-bindgen-cli --version $version --locked"; exit 1; }
if [ "$out" = wasm-release ]; then
  for tool in wasm-opt brotli pngquant; do wants "$tool" "Or build with --fast, which goes without."; done
fi

# The program names its source files when it fails. Not with the folders of whoever built it. To try
# things out it may, and then several copies of the repository can share what is built.
if [ "$profile" != dev ]; then
  export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$root=."$'\x1f'"--remap-path-prefix=$HOME=~"
fi
cargo build -p cc_client --bin cc_client --target wasm32-unknown-unknown \
  --no-default-features --features wasm-agent --profile "$profile" --target-dir "$target_dir"

rm -rf dist
mkdir -p dist/play
cp site/index.html dist/
# The pictures the landing page shows, from the game's own; site/assets has what the game has not.
grep -oE '(src|href)="assets/[^"]+"' site/index.html | cut -d'"' -f2 | sort -u | while read -r picture; do
  mkdir -p "dist/$(dirname "$picture")"
  cp "$picture" "dist/$picture" 2>/dev/null || cp "site/$picture" "dist/$picture"
done
[ -d site/assets/screenshots ] && cp -r site/assets/screenshots dist/assets/

# The program, and what else the page starts with.
build=$(mktemp -d)
cp site/play/*.js site/play/*.webp site/play/luau.wasm "$build/"
wasm-bindgen "$target_dir/wasm32-unknown-unknown/$out/cc_client.wasm" \
  --out-dir "$build" --target web --no-typescript
if [ "$out" = wasm-release ]; then
  wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "$build/cc_client_bg.wasm" -o "$build/cc_client_bg.wasm"
fi
sed -i.bak "s/^const PROGRAM_BYTES = .*/const PROGRAM_BYTES = $(wc -c < "$build/cc_client_bg.wasm" | tr -d ' ');/" \
  "$build/play.js" && rm "$build/play.js.bak"
# They stand in a folder named after what they hold. So a browser may keep them for good (caddy.conf),
# and never mixes two versions.
name=build-$(cat "$build"/* | git hash-object --stdin | cut -c1-12)
mv "$build" "dist/play/$name" && chmod 755 "dist/play/$name"
# The few letters of the title come with the page, so that it is complete at its first picture.
letters=$(base64 < site/play/title.woff2 | tr -d '\n')
sed -e "s#url(build/title.woff2)#url(data:font/woff2;base64,$letters)#" -e "s#build/#$name/#g" \
  site/play/index.html > dist/play/index.html
sed -i.bak "s#play/build/#play/$name/#g" dist/index.html && rm dist/index.html.bak

# Which version this is: /play/version.txt
git describe --always --dirty > dist/play/version.txt 2>/dev/null || true

# The art the game loads. Missions and the UI font are inside the program.
mkdir -p dist/play/assets
cp -r assets/sprites assets/portraits assets/battles dist/play/assets/
[ -d assets/audio ] && cp -r assets/audio dist/play/assets/
find dist -name '.gitkeep' -delete
# 256 colours of its own per picture are plenty for this art; pngquant leaves the few alone where
# they are not (exit codes 98 and 99).
if [ "$out" = wasm-release ]; then
  find dist/play/assets -name '*.png' -print0 \
    | xargs -0 -P 4 -n 24 pngquant --quality 80-97 --skip-if-larger --strip --force --ext .png -- || true
fi

# A server that finds x.br beside x sends it as it is, without packing it anew
# for every visitor (Caddy: `file_server { precompressed br gzip }`).
if [ "$out" = wasm-release ]; then
  find dist -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.html' -o -name '*.css' -o -name '*.json' \) -print0 \
    | xargs -0 -P 4 -n 1 sh -c 'brotli -kf -q 11 "$0"; gzip -kf -9 "$0"'
fi
du -sh dist dist/play/build-*/cc_client_bg.wasm* | sed 's/^/  /'
