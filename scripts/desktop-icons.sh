#!/usr/bin/env bash
# Rasterize the source logo once per size, then package the PNGs for Windows and macOS.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
tmp=$(mktemp -d)
trap 'rm -r -- "$tmp"' EXIT
for n in 16 20 24 32 40 48 64 96 128 256 512 1024; do
    rsvg-convert -w "$n" -h "$n" assets/snappin.svg -o "$tmp/$n.png"
done
magick "$tmp"/{16,20,24,32,40,48,64,96,128,256}.png -depth 8 -strip assets/snappin.ico
python3 - "$tmp" <<'PY'
from pathlib import Path
from struct import pack
import sys

# Each ICNS chunk contains the original PNG stream and an eight-byte header.
def chunk(kind, data):
    return pack(">4sI", kind, len(data) + 8) + data

icons = [(b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic07", 128),
         (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024), (b"ic11", 32),
         (b"ic12", 64), (b"ic13", 256), (b"ic14", 512)]
payload = b"".join(chunk(k, (Path(sys.argv[1]) / f"{n}.png").read_bytes()) for k, n in icons)
Path("assets/snappin.icns").write_bytes(chunk(b"icns", payload))
PY
