#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
[[ $(uname -s) == Linux ]] || { echo '此脚本只打包 Linux 版。Windows 和 macOS 请使用 scripts/package-desktop.py。' >&2; exit 1; }
target_dir=${CARGO_TARGET_DIR:-target}
cargo build --release --locked --target-dir "$target_dir"
binary=$target_dir/release/snappin
version=$("$binary" --version)
name=SnapPin-${version#SnapPin }-linux-$(uname -m)
mkdir -p dist
stage=$(mktemp -d dist/.stage.XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/$name"/{assets,scripts}
install -m 755 "$binary" "$stage/$name/snappin"
install -m 755 scripts/install.sh "$stage/$name/scripts/"
install -m 644 assets/{snappin.desktop,snappin.svg,niri.kdl,FONT-LICENSE.txt} "$stage/$name/assets/"
install -m 644 README.md README.zh-CN.md "$stage/$name/"
cp -R docs "$stage/$name/"
tar -C "$stage" --owner=0 --group=0 -czf "$stage/$name.tar.gz" "$name"
(cd "$stage" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
mv -f -- "$stage/$name.tar.gz" "$stage/$name.tar.gz.sha256" dist/
printf '已生成 dist/%s.tar.gz 和 SHA-256 校验文件\n' "$name"
