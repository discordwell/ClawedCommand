#!/usr/bin/env bash
# Download the Whisper speech model that voice control needs.
#
#   scripts/fetch_voice_model.sh            # base.en (default, 148 MB)
#   scripts/fetch_voice_model.sh tiny.en    # smaller and faster, less accurate (78 MB)
#
# The model lands in assets/voice/ (gitignored) and is checked against its
# sha256. Running it again with the model in place does nothing.
# VOICE_MODEL_DIR overrides the destination; VOICE_MODEL_BASE_URL the mirror.
set -euo pipefail

name=${1:-base.en}
case "$name" in
  base.en) sha256=a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002 ;;
  tiny.en) sha256=921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f ;;
  *) echo "usage: $0 [base.en|tiny.en]" >&2; exit 2 ;;
esac

repo=$(cd "$(dirname "$0")/.." && pwd)
dir=${VOICE_MODEL_DIR:-$repo/assets/voice}
base_url=${VOICE_MODEL_BASE_URL:-https://huggingface.co/ggerganov/whisper.cpp/resolve/main}
file=ggml-$name.bin
dest=$dir/$file

sha_of() {
  if command -v shasum >/dev/null; then shasum -a 256 "$1" | cut -d' ' -f1
  else sha256sum "$1" | cut -d' ' -f1; fi
}

if [ -f "$dest" ] && [ "$(sha_of "$dest")" = "$sha256" ]; then
  echo "$file already present in $dir"
  exit 0
fi

mkdir -p "$dir"
tmp=$(mktemp "$dir/.$file.XXXXXX")
trap 'rm -f "$tmp"' EXIT
echo "Downloading $file from $base_url ..."
curl -fL --retry 3 --retry-delay 2 --progress-bar -o "$tmp" "$base_url/$file"
got=$(sha_of "$tmp")
if [ "$got" != "$sha256" ]; then
  echo "checksum mismatch for $file: expected $sha256, got $got" >&2
  exit 1
fi
chmod 644 "$tmp"
mv "$tmp" "$dest"
trap - EXIT
echo "Saved $dest"
