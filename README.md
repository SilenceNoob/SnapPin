# SnapPin

**English** · [简体中文](README.zh-CN.md)

SnapPin keeps screenshots, notes, and color swatches above your other windows. Capture a region, mark it up, and pin it in place while you work. You can also pin an image from a file or turn clipboard text into a floating note.

[Quick start](#quick-start) · [Pins](#working-with-pins) · [Annotation](#capture-and-annotation) · [Shortcuts](#global-shortcuts) · [Files and privacy](#files-and-privacy) · [Command line](#command-line) · [Build from source](#build-from-source)

![An annotated landscape, a pinned #8581BD color swatch, and a note with a photography schedule](docs/images/pins.png)

## Quick start

SnapPin 0.6.0 is built with Rust and egui. It supports English and Simplified Chinese on Windows, macOS and Linux.

If you have the source code, [build SnapPin for your platform](#build-from-source). If you have a packaged build, extract it first.

| Platform | Launch | Tested so far |
| --- | --- | --- |
| Windows 10 / 11, x64 | Double-click `SnapPin.exe`. | The Windows build passed desktop tests under Wine. Native Windows testing is pending. |
| macOS 14+, Apple silicon and Intel | Move `SnapPin.app` to Applications and open it. | Both architectures compiled and linked. The universal bundle was checked on Linux. It still needs a test run on a Mac. |
| Linux, Wayland | Run `./snappin doctor`, then `./snappin` in the extracted directory. | Tested in isolated niri and Sway sessions. In-app global shortcut setup requires niri on Linux. |

The Windows build is unsigned. The Mac app has an ad hoc signature and hasn't been notarized by Apple. macOS may block a downloaded copy. On your first capture, allow SnapPin to record the screen in **System Settings → Privacy & Security**. Quit and reopen the app if prompted. You can pin files and clipboard content without screen recording permission.

### Choose your language

Open [**Preferences → Language**](docs/images/preferences-en.png) using the sliders icon in the upper right. Choose **Follow system** (the default), **简体中文** or **English**. The panel, tools and tray or menu bar update immediately. SnapPin saves the choice in `settings.json` and keeps your pins and history intact.

**Follow system** uses the first supported language in your system preferences. All Chinese variants use Simplified Chinese. If no supported language is available, SnapPin uses English. System dialogs and messages from the OS can still follow the desktop language.

### Start at login

Turn on [**Preferences → Start at login**](docs/images/preferences-en.png) to run SnapPin in the background the next time you sign in. It is off by default. Open the hub from the tray, the Mac menu bar or `snappin hub`. Turning the option off keeps the current session, pins and history intact.

- **Linux** uses [XDG Autostart](https://specifications.freedesktop.org/autostart/latest/) in `$XDG_CONFIG_HOME/autostart/snappin.desktop` (normally `~/.config/autostart/snappin.desktop`). A standard systemd niri session reads this file. Other compositors need an XDG autostart runner. Use only one startup method if you already launch SnapPin from your compositor config.
- **Windows** uses the current user's `SnapPin` [Run entry](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys). If Windows blocks it, check **Settings → Apps → Startup**.
- **macOS** uses the [main app login item](https://developer.apple.com/documentation/servicemanagement/smappservice/mainapp). Open the packaged `SnapPin.app` from Applications and allow it in **System Settings → General → Login Items** if prompted.

Reopen Preferences to refresh the registration. Turn the option off before moving or removing SnapPin. After a move, launch the new copy and turn the option back on.

### Make your first pin

1. In the main window (the **hub**), click **Capture** or press `F1`. The screen freezes. Drag over the area you want to keep.
2. Press `A` and drag to draw an arrow, or press `T`, click, and type a label. Press `Enter` to finish typing.
3. Press `Ctrl+T` to pin the selection where you captured it. Drag the pin to move it, scroll to zoom, or hold `Ctrl` while scrolling to adjust opacity.
4. To keep a copy on disk, click the pin and press `Ctrl+S`. Use `Ctrl+C` to copy it instead.

**Try the color swatch above.** Copy `#8581BD`, open the hub, and press `F3` or click **Pin clipboard**. SnapPin shows the color and its RGB values. The same action accepts images and plain text. To pin a file, click **Open image** or press `Ctrl+O`.

On macOS, you can use `Cmd` in place of `Ctrl` for built-in actions. Some keyboards require `fn` for function keys. By default, `F1` and `F3` work when SnapPin has focus. [Set up global shortcuts](#global-shortcuts) to use them from other apps.

| [Dark theme](docs/images/en/control.png) | [Light theme](docs/images/en/control-light.png) |
| --- | --- |
| ![Dark hub with Capture and Pin clipboard buttons](docs/images/en/control.png) | ![Light hub with the theme switch at the top right](docs/images/en/control-light.png) |

Use the sun or moon at the top right to switch themes. Closing the hub leaves SnapPin running. Reopen it from the system tray, the Mac menu bar, or `snappin hub`. Use the power button at the bottom right or `snappin quit` to exit.

## Working with pins

Hover over a pin to reveal its toolbar. Right-click for the [full menu](docs/images/en/menu-light.png). Click the pin before using keyboard shortcuts. On niri, pins stay visible when you switch workspaces.

| Action | How |
| --- | --- |
| Move | Drag or nudge with the arrow keys. Hold `Shift` for larger steps. |
| Zoom or change opacity | Scroll or use `+` / `-` to zoom. Hold `Ctrl` to adjust opacity instead. `0` resets both and fits large images on screen. |
| Toggle thumbnail | Middle-click or hold `Shift` and double-click. |
| Rotate or flip | `1` rotates left, `2` rotates right, `3` flips horizontally, and `4` flips vertically. |
| Annotate again | Press `Space` to edit and `Enter` to apply. `Esc` cancels. Applied marks become part of the image. |
| Copy, save, or sample | `Ctrl+C` copies the image, `Ctrl+S` saves a PNG, and `C` copies the color under the pointer. Display zoom, opacity, and shadows stay out of the exported image. |
| Click through a pin | Press `X` to send clicks to the window underneath. Use **Pins** or `snappin unlock` to turn click-through off. |
| Hide | Double-click, press `Esc`, or use `Ctrl+W`. The pin stays in **Pins**. |
| Recover all pins | `snappin restore` brings back hidden and off-screen pins and turns off click-through. |
| Remove | Press `Delete`, or `Backspace` on a Mac. This removes the pin from the session. **Saved files stay on disk.** |

## Capture and annotation

SnapPin hides its own windows before capturing. Drag to select a region, or click a detected window to select its visible bounds. Any windows covering that area will appear in the screenshot. In **Preferences**, you can toggle the magnifier, window detection, and whether to include the pointer.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/en/capture-light.png">
  <img src="docs/images/en/capture.png" alt="A 1020 × 520 selection with arrows, numbered labels, and the annotation toolbar and color palette below it">
</picture>

| Task | Controls |
| --- | --- |
| Select a display | `Ctrl+A` selects the display under the pointer. `Ctrl+Shift+A` selects all displays. Hold `Shift` while dragging a new selection to make a square. |
| Refine the selection | `V` returns to the selection tool. Drag the selection or one of its eight handles. Arrow keys move it, `Shift` + arrows adjust the bottom-right corner, and `Ctrl` increases the step. |
| Draw | `R` rectangle, `O` ellipse, `L` line, `A` arrow, `P` pen, `H` highlighter. Hold `Shift` to constrain shapes or angles. |
| Add labels | `N` places a numbered marker. `T` starts text entry. Use `Ctrl+V` to paste, `Shift+Enter` for a new line, and `Enter` to finish. |
| Cover details | `M` pixelates, `B` blurs, and `D` covers an area with a solid color. For sensitive details, use a solid cover and inspect the exported file. |
| Adjust tools | `Tab` opens the color and stroke palette. Scroll with a drawing tool active to change its width. |
| Draw under the toolbar | Hold `Space` after selecting a region to hide the toolbar and outline temporarily. You can keep drawing. |
| Correct a mark | Press `E` and click a mark to erase it. `Ctrl+Z` undoes, and `Ctrl+Y` or `Ctrl+Shift+Z` redoes. |
| Pick a color | Point at a pixel and press `C` to copy its original `#RRGGBB` value and leave capture mode. See the [pixel magnifier](docs/images/magnifier.png). |
| Finish | `Enter` or `Ctrl+C` copies the capture. `Ctrl+T` or middle-click pins it. `Ctrl+S` saves a PNG. Right-click to step back. `Esc` dismisses text entry or the palette first, then cancels the capture. |

A single-display crop preserves the original pixels. A selection spanning displays uses the highest pixel density in the selection, resamples lower-density areas, and leaves gaps transparent. On Windows, the UI uses the system DPI, so its physical size may vary across monitors. Protected content may appear blank.

## Global shortcuts

**Global shortcuts are off by default.** From the hub, open **Preferences → Global shortcuts**, or run `snappin shortcuts`. Preview the settings in [dark](docs/images/en/global-shortcuts.png) or [light](docs/images/en/global-shortcuts-light.png) mode.

1. Choose **Suggested** or **F1 / F3**. To record a custom combination, click a key field and press the keys. Pair letters and numbers with `Ctrl`, `Alt`, or `Super`. Press `Esc` to cancel or `Backspace` to clear. Recording times out after 15 seconds.
2. Click **Review & enable**, check the bindings and file paths, then click **Enable**. A global binding can take a key away from the active app, including `F1` for Help or `F3` for Find.
3. To revise a binding, choose **Review changes → Apply changes**. To remove all bindings, choose **Disable** and confirm. The [hub shows the active shortcuts](docs/images/en/control-custom.png) after confirmation.

| Action | Recommended | F1 / F3 preset |
| --- | --- | --- |
| Capture | `Ctrl+Alt+A` | `F1` |
| Pin from clipboard | `Ctrl+Alt+V` | `F3` |
| Show or hide all pins | `Ctrl+Alt+H` | `Shift+F3` |
| Recover all pins | Unassigned | `Ctrl+Shift+F3` |
| Open the hub | `Ctrl+Alt+P` | `Super+F3` |
| Turn off click-through | Unassigned | Unassigned |

**Windows and macOS** register shortcuts while SnapPin is running. Quitting releases them. The next launch restores the bindings from `hotkeys.json`. If a change fails, SnapPin keeps your previous settings. `Super` means `Win` on Windows and `Cmd` on a Mac. For global bindings on macOS, `Alt` means Option and `Ctrl` still means Control.

**niri** can launch SnapPin from a shortcut even after you quit. Confirm the executable path before enabling bindings. Disable them before moving or uninstalling the executable.

<details>
<summary>How SnapPin updates niri and checks for conflicts</summary>

SnapPin checks the main niri config and its includes, then runs `niri validate` before applying changes. By default it uses `$XDG_CONFIG_HOME/niri/config.kdl`, usually `~/.config/niri/config.kdl`. If you specify a custom config with `niri -c`, set `NIRI_CONFIG` to the same absolute path when launching SnapPin.

On first enable, SnapPin keeps a backup named `config.kdl.snappin.bak`, writes `snappin-hotkeys.kdl` alongside it, and adds one optional include to the main config. Existing backups are preserved. Later edits update the shortcut file. Disabling removes the include and managed file while keeping the backup and your other edits.

If the main config is a symlink or hard link, or the managed file has been edited by hand, inspect the files before retrying. Use `snappin shortcuts-check Print Super+Shift+S` for a read-only check. If you prefer manual bindings, see the [niri example](assets/niri.kdl) and avoid defining the same keys twice.

</details>

## Files and privacy

- **Saved images** go into `SnapPin` under your system Pictures folder, with `~/Pictures/SnapPin` as the fallback. Click **Save folder** to open it. You can change the folder in Preferences. SnapPin gives each PNG a timestamped name and adds a number if the name already exists. SnapPin never automatically deletes saved images.
- **Pins and recent captures** live in memory. Quitting clears both. Disabling **History** clears recent captures immediately and leaves existing pins in place. History holds up to 16 images or 192 MiB, whichever limit comes first.
- **Screen and clipboard data** are read when you request a capture or paste. SnapPin processes them locally and doesn't upload your images, text, or window information. Your clipboard manager may keep its own copies.

SnapPin reads the login item from the system and stores other preferences in `settings.json` in the following directories. On Windows and macOS, `hotkeys.json` lives alongside it.

| System | Settings directory |
| --- | --- |
| Windows | `%APPDATA%\snappin` |
| macOS | `~/Library/Application Support/snappin` |
| Linux | `$XDG_CONFIG_HOME/snappin`, usually `~/.config/snappin` |

Set `SNAPPIN_SAVE_DIR` to an absolute path before launching a new instance to override the default save folder. A folder chosen in Preferences takes priority. Set `SNAPPIN_NO_TRAY=1` to disable the tray or menu bar icon.

<details>
<summary>Image formats and limits</summary>

SnapPin opens PNG, JPEG, WebP, BMP, and still frames from GIF files. It saves PNGs. Input files can be up to 128 MiB. Each image is limited to 32,768 pixels per side and 50,331,648 pixels total. The session supports up to 48 pins with a combined 512 MiB of uncompressed RGBA data. History, display textures, and temporary export buffers use additional memory.

</details>

## Command line

If SnapPin is already running, it handles new requests in the same session. The examples below assume `snappin` is on your `PATH`. For an extracted build, use `.\SnapPin.exe` in PowerShell or `./snappin` on Linux. On macOS, use `/Applications/SnapPin.app/Contents/MacOS/snappin`.

| Command | Effect |
| --- | --- |
| `snappin` or `snappin hub` | Open the hub. |
| `snappin snip` | Start a screenshot. |
| `snappin paste` | Pin the clipboard image, text, or a color such as `#ABC`, `#8581BD`, or `rgb(133, 129, 189)`. Images take priority. |
| `snappin pin "reference image.png"` | Pin a local image. |
| `snappin toggle` | Hide all pins if any are visible, otherwise show them all. |
| `snappin restore` | Bring every pin back on screen and turn off click-through. |
| `snappin unlock` | Turn off click-through without revealing hidden pins. |
| `snappin shortcuts` | Open global shortcut settings. |
| `snappin shortcuts-check [keys…]` | Inspect saved shortcuts and check key syntax. On niri, also check for configuration conflicts. |
| `snappin daemon` | Start without opening the hub. |
| `snappin doctor` | Check display and platform capabilities without capturing pixels or reading the clipboard. |
| `snappin quit` | Finish queued file operations and exit. |
| `snappin --help` or `snappin --version` | Print usage or the version. |

## Build from source

Use **Rust 1.95 or later** and run the commands from the repository root. Packaging is optional. The scripts write archives and matching `.sha256` files to `dist/`. Windows and macOS packaging also requires Python 3.9 or later.

### Windows

Install the x64 MSVC Rust toolchain, Visual Studio C++ Build Tools, and the Windows SDK. In PowerShell, build and open the app.

```powershell
cargo build --release --locked
.\target\release\snappin.exe
```

To create `SnapPin-0.6.0-windows-x86_64.zip`, run `py -3 scripts/package-desktop.py windows`. With the `x86_64-pc-windows-gnu` Rust target, a MinGW-w64 linker, and `windres`, use `python3 scripts/package-desktop.py windows-gnu` instead.

### macOS

Install the Xcode Command Line Tools and a macOS 14 or newer SDK. To run on the current architecture, use the following command.

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo run --release --locked -- hub
```

To build `SnapPin-0.6.0-macos-universal.zip` for both Apple silicon and Intel, install both Rust targets and run the packaging script. It uses `lipo` to combine the binaries and `codesign` to apply and verify an ad hoc signature.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 scripts/package-desktop.py macos
```

### Linux on Wayland

Build with a C toolchain, `pkg-config`, Wayland client and EGL libraries, libxkbcommon, and an EGL driver with OpenGL ES 3 support. SnapPin bundles a small font for Chinese UI text. For Chinese notes and annotations, install a full CJK font and `fc-match`. On Arch Linux and CachyOS, the relevant packages include `base-devel`, `wayland`, `libxkbcommon`, `libglvnd`, `fontconfig`, and `noto-fonts-cjk`.

```sh
cargo build --release --locked
./target/release/snappin doctor
./target/release/snappin
```

The compositor must support Layer Shell, wlr-screencopy, viewporter, and `wl_shm`. Clipboard integration also requires ext or wlr data control. Window detection on Linux uses niri IPC. File dialogs use XDG Desktop Portal with a Zenity fallback. `xdg-open` opens the save folder. X11 is unsupported.

Run `./scripts/package.sh` to create the archive, named `SnapPin-0.6.0-linux-x86_64.tar.gz` on x86_64. To install locally from a release build or an extracted archive, preview the paths first.

```sh
./scripts/install.sh --dry-run
./scripts/install.sh
```

The installer places the executable, desktop entry, icon, and [niri shortcut example](assets/niri.kdl) under `~/.local`. It leaves your shortcuts and login settings alone. Use `--prefix /absolute/path` for a different location or `--force` to replace existing files. To uninstall, turn off Start at login, disable managed niri shortcuts and remove the four paths shown by `--dry-run` with the same prefix.

## Project notes

Scrolling capture, OCR, HDR color management, and restoring pins across restarts are outside the scope of 0.6.0. The [desktop guide](docs/DESKTOP.md), [design notes](docs/PLAN.md), and [test report](docs/TESTING.md) are available in Chinese.

Windows and macOS include a subset of Noto Sans CJK SC for the interface, distributed under the [SIL Open Font License](assets/FONT-LICENSE.txt). Normal builds use the checked-in assets. Maintainers can regenerate the icons and font subset on Linux with `scripts/desktop-icons.sh` and `scripts/subset-font.sh`.
