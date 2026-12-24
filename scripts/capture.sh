#!/bin/sh
# Capture the gallery at 100% under Xvfb (software rendering).
# Usage: scripts/capture.sh [output.png] [page]   page: 0..6 (GPUI98_PAGE)
set -eu
cd "$(dirname "$0")/.."
OUT="${1:-captures/gallery.png}"
PAGE="${2:-0}"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --example gallery --features aliased-text
Xvfb :99 -screen 0 900x720x24 &
XVFB=$!
sleep 1
GPUI98_PAGE="$PAGE" DISPLAY=:99 ./target/debug/examples/gallery &
APP=$!
trap 'kill $APP $XVFB 2>/dev/null || true' EXIT
sleep 4
DISPLAY=:99 xdotool search --name gallery windowactivate mousemove 400 95 click 1 2>/dev/null || true
sleep 1
DISPLAY=:99 xdotool mousemove 5 5
DISPLAY=:99 ffmpeg -y -loglevel error -f x11grab -video_size 900x720 \
  -i :99 -vf crop=760:470:82:60 -frames:v 1 "$OUT"
kill $APP 2>/dev/null || true
echo "saved $OUT (page $PAGE)"
