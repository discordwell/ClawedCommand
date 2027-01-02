#!/usr/bin/env bash
# The film on the start page (site/index.html), from the pictures that tools/film.mjs took: a loop whose
# end runs over into its beginning, as WebM and MP4, and its first picture.
#   tools/film.sh FOLDER FIRST-PICTURE     such as: tools/film.sh /tmp/film 140
# Needs ffmpeg with libvpx-vp9, libx264 and libwebp.
set -euo pipefail
pictures=$1 first=$2
out=$(cd "$(dirname "$0")/.." && pwd)/site/assets/screenshots
rate=30 seam=12
many=$(find "$pictures" -name '*.png' | wc -l)
length=$((many - seam))
turn=$((first - seam))
loop="[0]split[a][b];
  [a]trim=start_frame=$seam,setpts=PTS-STARTPTS[most];[b]trim=end_frame=$seam,setpts=PTS-STARTPTS[begin];
  [most][begin]xfade=duration=$((seam * 1000 / rate))ms:offset=$(((length - seam) * 1000 / rate))ms,split[c][d];
  [c]trim=start_frame=$turn,setpts=PTS-STARTPTS[late];[d]trim=end_frame=$turn,setpts=PTS-STARTPTS[early];
  [late][early]concat,format=yuv420p"
film() { ffmpeg -y -loglevel error -framerate "$rate" -i "$pictures/%04d.png" -filter_complex "$loop" -an "$@"; }
film -c:v libvpx-vp9 -crf 44 -b:v 0 -row-mt 1 -deadline good -cpu-used 1 "$out/watch.webm"
film -c:v libx264 -preset veryslow -crf 27 -movflags +faststart "$out/watch.mp4"
ffmpeg -y -loglevel error -i "$(printf "$pictures/%04d.png" "$first")" -c:v libwebp -quality 72 "$out/watch.webp"
ls -l "$out"/watch.*
