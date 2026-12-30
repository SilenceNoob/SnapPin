#!/usr/bin/env bash
# Keep the Chinese UI legible on systems without an installed Chinese font.
# Regenerate from Noto Sans CJK SC (SIL OFL). Requires fontconfig + fonttools.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
mapfile -t face < <(fc-match -f '%{file}\n%{index}\n%{family}\n' 'Noto Sans CJK SC:style=Regular')
[[ ${face[2]} == *"Noto Sans CJK SC"* ]] || exit 1
tmp=$(mktemp)
trap 'rm -- "$tmp"' EXIT
find src -type f -name '*.rs' -exec cat {} + > "$tmp"
pyftsubset "${face[0]}" --font-number="${face[1]}" --text-file="$tmp" \
    --output-file=assets/zh-ui.otf --name-IDs='0,1,2,3,4,5,6,13,14' \
    --no-hinting --no-layout-closure --layout-features=''
