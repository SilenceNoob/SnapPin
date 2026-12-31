#!/usr/bin/env bash
# Opt-in integration test for the Windows binary, run from a Linux host.
# Launch all GUI commands *inside* a fresh virtual display and Wine prefix.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
bin=$(realpath -- "${1:?Usage: tests/windows-wine.sh path/to/SnapPin.exe}")
[[ -s "$bin" ]] || { echo 'Usage: tests/windows-wine.sh path/to/SnapPin.exe' >&2; exit 2; }
root=$(mktemp -d)
trap 'rm -r -- "$root"' EXIT
mkdir -p "$root"/{runtime,home}
chmod 700 "$root/runtime"
cp -- "$bin" "$root/SnapPin.exe"
rsvg-convert --width=660 --height=354 tests/landscape.svg |
    magick png:- -alpha set -channel A -evaluate set 67% +channel -depth 8 "PNG32:$root/山谷 光影.png"
cd -- "$root"
env -i PATH="$PATH" LD_LIBRARY_PATH="${LD_LIBRARY_PATH:-}" LANG=C.UTF-8 \
    HOME="$root/home" XDG_RUNTIME_DIR="$root/runtime" XDG_SESSION_TYPE=x11 \
    DBUS_SESSION_BUS_ADDRESS="unix:path=$root/runtime/no-bus" GSETTINGS_BACKEND=memory LIBGL_ALWAYS_SOFTWARE=1 \
    WINEARCH=win64 WINEPREFIX="$root/prefix" WINEDEBUG=-all \
    WINEDLLOVERRIDES='winemenubuilder.exe=d;mscoree=d;mshtml=d' \
    SNAPPIN_SAVE_DIR='C:\SnapPinTests\截图 图片' \
    xvfb-run -a -s '-screen 0 1440x900x24 -nolisten tcp -noreset' bash -seu <<'LAB'
set -o pipefail
[[ -n "$DISPLAY" && "$WINEPREFIX" == "$PWD/prefix" ]]
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
export XDG_CACHE_HOME="$HOME/.cache"
saved="$WINEPREFIX/drive_c/SnapPinTests/截图 图片"
# Some Xvfb versions create a 1440x900 root but advertise 1280x1024 via
# RandR, which Wine uses to initialize the Windows desktop.
if ! xrandr --query | grep -F ' connected ' | grep -F '1440x900+' >/dev/null; then
    xrandr --newmode SnapPin1440 106.5 1440 1520 1672 1904 900 903 909 934 -hsync +vsync
    xrandr --addmode screen SnapPin1440
    xrandr --output screen --mode SnapPin1440
fi
xcompmgr -n >compositor.log 2>&1 &
compositor=$!
trap 'kill "$compositor" 2>/dev/null || true; wineserver -k || true; wineserver -w || true' EXIT
wineboot --init
[[ "$(xdotool getdisplaygeometry)" == '1440 900' ]]
wine SnapPin.exe doctor
wine SnapPin.exe shortcuts-check F7
wine SnapPin.exe hub &
app=$!
wait_for() {
    for i in {1..80}; do
        if "$@"; then return; fi
        sleep 0.1
    done
    echo "Timed out waiting for $*" >&2
    xwininfo -root -tree >&2
    exit 1
}
window_at() {
    xwininfo -root -tree | grep -F '"SnapPin":' | grep -F "$1" >/dev/null
}
no_window() { ! window_at "$1"; }
saved_count() {
    local files=("$saved"/*.png)
    [[ -s "${files[0]}" && ${#files[@]} -eq $1 ]]
}
wait_for window_at '1440x900+0+0'
keys="$WINEPREFIX/drive_c/users/$(id -un)/AppData/Roaming/snappin/hotkeys.json"
settings="$(dirname "$keys")/settings.json"
[[ ! -e "$settings" ]]
# Switch languages in the running process and check each saved preference
# from a second invocation. Wine's clean test profile uses English.
wine SnapPin.exe --help > help-system.txt
grep -Fq 'Open the control panel' help-system.txt
xdotool mousemove 930 257 click 1 sleep 0.25 mousemove 786 361 click 1
wait_for test -s "$settings"
grep -Fq '"language": "zh-CN"' "$settings"
wine SnapPin.exe --help > help-zh.txt
grep -Fq '打开控制台' help-zh.txt
xdotool mousemove 920 361 click 1
wait_for grep -Fq '"language": "en"' "$settings"
wine SnapPin.exe --help > help-en.txt
cmp help-system.txt help-en.txt
xdotool mousemove 650 361 click 1
wait_for grep -Fq '"language": "system"' "$settings"
# Test the current user's actual Run value only inside this disposable prefix.
run_key='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
login_item() { wine reg query "$run_key" /v SnapPin 2>/dev/null; }
no_login_item() { ! login_item >/dev/null; }
registered() { login_item | grep -F "\"$exe\" daemon" >/dev/null; }
exe=$(winepath -w "$PWD/SnapPin.exe")
no_login_item
xdotool mousemove 968 546 click 1
wait_for registered
xdotool mousemove 480 546 click 1
wait_for no_login_item
xdotool mousemove 480 546 click 1
wait_for registered
# Settings -> record F7 -> review -> confirm. First launch must not register anything.
[[ ! -e "$keys" ]]
xdotool mousemove 712 314 click 1 sleep 0.25 \
    mousemove 815 317 click 1 sleep 0.15 key F7 sleep 0.25 mousemove 920 650 click 1 sleep 0.3
[[ ! -e "$keys" ]]
xdotool mousemove 798 650 click 1
wait_for test -s "$keys"
grep -Fq '"F7"' "$keys"
wine SnapPin.exe quit
wait "$app"
registered
# Let Wine process the Run command during a simulated login. Launching
# SnapPin ourselves here would not test the actual startup mechanism.
running() { wine tasklist | grep -i '^SnapPin\.exe ' >/dev/null; }
stopped() { ! running; }
wineboot
wait_for running
sleep 0.5
no_window '1440x900+0+0'
wine SnapPin.exe hub
wait_for window_at '1440x900+0+0'
# Simulate an OS-disabled login item. Clicking the guidance does not delete
# it. Only the separate remove button unlinks it, leaving OS approval alone.
approval='HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
wine reg add "$approval" /v SnapPin /t REG_BINARY /d 030000000000000000000000 /f
xdotool mousemove 930 257 click 1 sleep 0.25 mousemove 480 546 click 1 sleep 0.2
registered
xdotool mousemove 968 546 click 1
wait_for no_login_item
wine reg query "$approval" /v SnapPin | grep -F '030000000000000000000000' >/dev/null
# A custom startup command added while the panel is open must survive.
wine reg add "$run_key" /v SnapPin /t REG_SZ /d "custom command" /f
xdotool mousemove 968 546 click 1 sleep 0.3
login_item | grep -F 'custom command' >/dev/null
wine reg delete "$run_key" /v SnapPin /f
xdotool key Escape
wait_for no_window '1440x900+0+0'
# Giving another Windows application input focus ensures F7 is a global binding.
wine notepad &
wait_for xdotool search --onlyvisible --name 'Notepad' >/dev/null
sleep 0.65
xdotool mousemove 365 227 click 1 sleep 0.2 key F7
wait_for window_at '1440x900+0+0'
xdotool mousemove 184 232 mousedown 1 sleep 0.12 mousemove 770 614 sleep 0.12 \
    mouseup 1 sleep 0.2 key a sleep 0.12 mousemove 239 495 mousedown 1 sleep 0.12 \
    mousemove 633 269 sleep 0.12 mouseup 1 sleep 0.2 key ctrl+t
wait_for window_at '586x382+184+232'
xdotool mousemove 424 432 click 1 sleep 0.15 key ctrl+s
wait_for saved_count 1
files=("$saved"/*.png)
[[ "$(magick identify -format '%wx%h' "${files[0]}")" == 586x382 ]]
# The capture contains a red arrow over the plain Notepad background.
magick "${files[0]}" -fx 'r>0.75 && g<0.5 && b<0.6 ? 1:0' -format '%[fx:mean]' info: \
    | awk '{exit !($1 > 0.001)}'
wine SnapPin.exe toggle
wait_for no_window '586x382'
wine SnapPin.exe restore
wait_for window_at '586x382'
xdotool mousemove 470 436 click 1 sleep 0.15 key x
wait_for no_window '586x382'
# The click and text go to Notepad behind the visible, input-transparent pin.
xdotool mousemove 490 447 click 1 sleep 0.2 type --delay 20 "SnapPin123"
xdotool key ctrl+a ctrl+c sleep 0.3
[[ $(timeout 3 xclip -selection clipboard -o) == SnapPin123 ]]
wine SnapPin.exe unlock
wait_for window_at '586x382'
sleep 0.3
xdotool mousemove 470 436 click 1 sleep 0.15 key Delete
wait_for no_window '586x382'
[[ -s "${files[0]}" ]]
# Translucent PNG -> pin -> Windows clipboard -> pin -> PNG, in the existing instance.
wine SnapPin.exe pin "山谷 光影.png"
wait_for window_at '660x354'
xdotool mousemove 700 430 click 1 sleep 0.15 key ctrl+c sleep 0.4 key Delete
wait_for no_window '660x354'
wine SnapPin.exe paste
wait_for window_at '660x354'
xdotool mousemove 700 430 click 1 sleep 0.15 key ctrl+s
wait_for saved_count 2
files=("$saved"/*.png)
magick compare -metric AE "山谷 光影.png" "${files[1]}" null: 2>difference.txt
wine SnapPin.exe quit
wait_for stopped
no_login_item
wineboot
sleep 0.5
stopped
echo 'Windows desktop checks passed'
LAB
