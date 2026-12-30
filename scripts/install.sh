#!/usr/bin/env bash
# This is an optional local install. It never starts an app or edits niri.
set -euo pipefail
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
prefix=$HOME/.local
force=no
dry=no

usage() {
    cat <<'EOF'
用法  scripts/install.sh [--prefix 绝对路径] [--dry-run] [--force]

默认安装到 $HOME/.local。只写可执行文件、菜单入口、图标与配置示例。
--dry-run  列出目标，不写入
--force    允许更新已有文件
不会更改快捷键、niri 设置或自启动。
EOF
}
die() {
    printf '%s\n' "$*" >&2
    exit 1
}

while (( $# )); do
    case "$1" in
        --help|-h) usage; exit 0 ;;
        --prefix) (( $# >= 2 )) || die '缺少 --prefix 的路径'; prefix=$2; shift ;;
        --force) force=yes ;;
        --dry-run) dry=yes ;;
        *) usage >&2; exit 2 ;;
    esac
    shift
done
# Reject ambiguous desktop Exec field codes and shell escapes. Quoting below
# handles embedded spaces, Unicode names, apostrophes and parentheses.
[[ $prefix == /* && $prefix != / ]] || die '安装目录必须是绝对路径，且不能是根目录。'
[[ ! $prefix =~ [[:cntrl:]] && $prefix != *['%"$\\`']* ]] || die '安装目录含有桌面入口不支持的字符。'
prefix=${prefix%/}
binary=$root/snappin
[[ -x $binary && -f $binary ]] || binary=$root/target/release/snappin
[[ -f $binary && -x $binary ]] || die '请先运行 cargo build --release --locked，或使用打包好的发行版。'
files=(bin/snappin share/applications/snappin.desktop share/icons/hicolor/scalable/apps/snappin.svg share/doc/snappin/niri.kdl)
sources=("$binary" "$root/assets/snappin.desktop" "$root/assets/snappin.svg" "$root/assets/niri.kdl")
for i in "${!files[@]}"; do
    file=$prefix/${files[i]}
    [[ -f ${sources[i]} ]] || die "缺少源文件  ${sources[i]}"
    printf '  %s\n' "$file"
    [[ $dry == yes ]] && continue
    if [[ -e $file || -L $file ]]; then
        [[ $force == yes && -f $file && ! -L $file ]] || die "目标已存在，请检查后使用 --force 更新普通文件  $file"
    fi
done
[[ $dry == yes ]] && exit 0

tmp=
cleanup() {
    if [[ -n $tmp ]]; then rm -f -- "$tmp"; fi
}
trap cleanup EXIT
for i in "${!files[@]}"; do
    file=$prefix/${files[i]}
    dir=${file%/*}
    mkdir -p -- "$dir"
    tmp=$(mktemp "$dir/.snappin.XXXXXXXX")
    if [[ $i == 1 ]]; then
        while IFS= read -r line; do
            case "$line" in
                'Exec=snappin '*) printf 'Exec="%s/bin/snappin" %s\n' "$prefix" "${line#Exec=snappin }" ;;
                *) printf '%s\n' "$line" ;;
            esac
        done <"${sources[i]}" >"$tmp"
        chmod 644 "$tmp"
    else
        mode=644
        if [[ $i == 0 ]]; then mode=755; fi
        install -m "$mode" -- "${sources[i]}" "$tmp"
    fi
    if [[ $force == yes ]]; then
        mv -fT -- "$tmp" "$file"
    else
        ln -T -- "$tmp" "$file"
        rm -- "$tmp"
    fi
    tmp=
done
printf '安装完成。可执行文件位于 %s/bin/snappin\n' "$prefix"
