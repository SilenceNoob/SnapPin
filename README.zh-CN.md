# SnapPin

[English](README.md) · **简体中文**

SnapPin 可以把截图、便签和色卡钉在其他窗口上方。框选屏幕上的一块内容，画上箭头、加好说明，就能原地钉住，边看边操作。你也可以直接钉住本地图片，或把剪贴板里的文字变成一张悬浮便签。

[快速上手](#快速上手) · [管理钉图](#管理钉图) · [截图与标注](#截图与标注) · [全局快捷键](#全局快捷键) · [文件与隐私](#文件与隐私) · [命令行](#命令行) · [从源码构建](#从源码构建)

![桌面上同时钉着一张标注过的风景截图、一张 #8581BD 色卡和一张拍摄计划便签](docs/images/pins.png)

## 快速上手

SnapPin 0.6.0 使用 Rust 和 egui 开发，Windows、macOS 和 Linux 均支持简体中文和英文。

如果你下载的是源码，请先[按平台构建](#从源码构建)。如果已经拿到发行包，解压后按下表启动。

| 平台 | 启动方式 | 验证情况 |
| --- | --- | --- |
| Windows 10 / 11，x64 | 双击 `SnapPin.exe`。 | 已通过 Wine 隔离桌面测试，仍需在 Windows 真机上验证。 |
| macOS 14 及以上，Apple 芯片和 Intel | 把 `SnapPin.app` 拖到“应用程序”并打开。 | 两种架构均已编译、链接，通用包已在 Linux 上核验，尚未在 Mac 上运行。 |
| Linux，Wayland | 在解压目录运行 `./snappin doctor`，再运行 `./snappin`。 | 已在隔离的 niri 和 Sway 会话中测试。Linux 版在程序内设置全局快捷键需要 niri。 |

Windows 版未签名。Mac 版使用临时签名，未经 Apple 公证，系统可能拦截从网络下载的副本。首次截图时，请在 **系统设置 → 隐私与安全性** 中允许 SnapPin 录制屏幕。如果系统提示重启应用，请退出并重新打开。钉住本地图片和剪贴板内容无需录屏权限。

### 切换界面语言

点击控制台右上角的调节图标，在 [**偏好设置 → 语言**](docs/images/preferences-zh.png) 中选择 **跟随系统**（默认）、**简体中文** 或 **English**。英文界面中的入口为 [**Preferences → Language**](docs/images/preferences-en.png)。切换后，控制台、工具栏、托盘或菜单栏立即更新。程序会把选择记在 `settings.json` 中，保留当前钉图和历史记录。

**跟随系统** 会按系统的语言偏好顺序选择首个支持的语言。各中文地区均显示简体中文，未匹配到支持的语言时显示英文。系统对话框和操作系统返回的消息可能仍使用系统语言。

### 开机自启动

在 [**偏好设置 → 开机自启动**](docs/images/preferences-zh.png) 打开开关。下次登录桌面时，SnapPin 会在后台运行，不弹出控制台。此选项默认关闭。可通过托盘、Mac 菜单栏或 `snappin hub` 唤出控制台。关闭开关后，当前进程、钉图和本次截图历史都会保留。

- **Linux** 使用 [XDG 自启动](https://specifications.freedesktop.org/autostart/latest/)，文件位于 `$XDG_CONFIG_HOME/autostart/snappin.desktop`，通常是 `~/.config/autostart/snappin.desktop`。用 systemd 启动的标准 niri 会话会读取它。其他桌面需支持 XDG 自启动。若已在合成器配置中手动启动 SnapPin，两种方式选一种即可。
- **Windows** 使用当前用户的 [Run 启动项](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys) `SnapPin`。若系统已禁用，请检查 **设置 → 应用 → 启动**。
- **macOS** 使用[应用登录项](https://developer.apple.com/documentation/servicemanagement/smappservice/mainapp)。请从“应用程序”打开打包好的 `SnapPin.app`，如需授权，前往 **系统设置 → 通用 → 登录项** 允许 SnapPin。

重新打开偏好设置可刷新启动项状态。移动或卸载程序前请先关闭开关。移动后，从新位置运行 SnapPin 并重新开启即可。

### 钉住第一张截图

1. 在控制台点击 **截取屏幕** 或按 `F1`。画面冻结后，拖动鼠标框选要保留的区域。
2. 按 `A` 拖动画箭头，或按 `T` 后单击输入文字。文字输入完成后按 `Enter` 确认。
3. 按 `Ctrl+T` 将选区原地钉住。拖动钉图可以移动位置，滚动滚轮可以缩放，按住 `Ctrl` 滚动可以调整不透明度。
4. 想把图片留在硬盘上，单击钉图后按 `Ctrl+S` 保存。要发给别人，可以按 `Ctrl+C` 复制。

**试试上图里的色卡。** 复制 `#8581BD`，打开控制台，按 `F3` 或点 **剪贴板钉图**。桌面上就会出现一张标有十六进制色值和 RGB 数值的色卡。同样的操作也能钉住图片和纯文字。要钉住本地文件，点 **打开图片** 或按 `Ctrl+O`。

Mac 上的应用内操作可以用 `Cmd` 代替 `Ctrl`。部分键盘需要按住 `fn` 才能使用功能键。默认情况下，`F1` 和 `F3` 在 SnapPin 获得焦点时生效。想在其他应用中直接截图或钉图，请先[设置全局快捷键](#全局快捷键)。

| [深色外观](docs/images/control.png) | [浅色外观](docs/images/control-light.png) |
| --- | --- |
| ![深色控制台，左侧截取屏幕，右侧剪贴板钉图](docs/images/control.png) | ![浅色控制台，右上角有主题切换按钮](docs/images/control-light.png) |

点击右上角的太阳或月亮切换外观。收起控制台后，SnapPin 仍在运行。可以从系统托盘、Mac 菜单栏或通过 `snappin hub` 重新打开控制台。要退出程序，点击右下角的电源按钮或运行 `snappin quit`。

## 管理钉图

鼠标移到钉图上方就能看到工具栏，右键打开[完整菜单](docs/images/menu-light.png)。使用键盘操作前，先单击要操作的钉图。在 niri 中切换工作区时，钉图仍会显示。

| 操作 | 方法 |
| --- | --- |
| 移动 | 拖动钉图或用方向键微调。按住 `Shift` 加快移动。 |
| 缩放和调节不透明度 | 用滚轮或 `+` / `-` 缩放，按住 `Ctrl` 改为调整不透明度。按 `0` 重置两项，过大的图片会缩到屏幕内。 |
| 切换缩略图 | 单击鼠标中键，或按住 `Shift` 双击。 |
| 旋转和翻转 | `1` 逆时针旋转，`2` 顺时针旋转，`3` 水平翻转，`4` 垂直翻转。 |
| 继续标注 | 按 `Space` 进入编辑，`Enter` 应用，`Esc` 取消。应用后的标注会合并到底图中。 |
| 复制、保存或取色 | `Ctrl+C` 复制图片，`Ctrl+S` 保存 PNG，`C` 复制指针下的色值。显示时的缩放、不透明度和阴影不会影响导出图片。 |
| 鼠标穿透 | 按 `X` 后可以点击钉图下方的窗口。通过 **钉图管理** 或 `snappin unlock` 解除穿透。 |
| 隐藏 | 双击、按 `Esc` 或 `Ctrl+W`。隐藏的钉图仍在 **钉图管理** 中。 |
| 全部找回 | `snappin restore` 让隐藏或移出屏幕的钉图重新显示，并解除全部穿透。 |
| 移除 | 按 `Delete`，Mac 上也可以按退格键 `Backspace`。移除只影响本次会话中的钉图，**已保存的文件仍在硬盘上**。 |

## 截图与标注

截图前，SnapPin 会暂时收起自己的窗口。拖动鼠标可手动框选，单击识别到的窗口可选中它在屏幕上的矩形区域。如果有其他窗口挡在上面，遮挡的内容也会进入截图。在 **偏好设置** 中可以开关放大镜、窗口识别和鼠标指针显示。

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/capture-light.png">
  <img src="docs/images/capture.png" alt="1020 × 520 像素的选区内有箭头、序号和文字标注，下方是工具栏与调色板">
</picture>

| 操作 | 方法 |
| --- | --- |
| 选择屏幕 | `Ctrl+A` 选中指针所在屏幕，`Ctrl+Shift+A` 选中所有屏幕。新建选区时按住 `Shift` 拖动可框出正方形。 |
| 调整选区 | 按 `V` 切回选择工具。拖动选区内部或八个调节点。方向键移动选区，`Shift` 加方向键调整右下边界，按住 `Ctrl` 增大步长。 |
| 绘图 | `R` 矩形，`O` 椭圆，`L` 直线，`A` 箭头，`P` 画笔，`H` 荧光笔。按住 `Shift` 可画正方形、正圆或限制线条角度。 |
| 添加说明 | `N` 添加序号。按 `T` 后单击输入文字，`Ctrl+V` 粘贴，`Shift+Enter` 换行，`Enter` 确认。 |
| 遮挡内容 | `M` 马赛克，`B` 模糊，`D` 实心遮挡。处理敏感信息时，建议用实心遮挡并检查导出结果。 |
| 修改样式 | `Tab` 打开颜色和粗细面板。使用绘图工具时，滚动滚轮可调节粗细。 |
| 临时隐藏工具栏 | 建立选区后按住空格键 `Space`，暂时隐藏工具栏和边框，此时仍能绘图。 |
| 修正标注 | 按 `E` 后单击要擦除的标注。`Ctrl+Z` 撤销，`Ctrl+Y` 或 `Ctrl+Shift+Z` 重做。 |
| 取色 | 用[像素放大镜](docs/images/magnifier.png)对准目标，按 `C` 复制原始像素的 `#RRGGBB` 色值并退出截图。 |
| 完成或取消 | `Enter` 或 `Ctrl+C` 复制，`Ctrl+T` 或中键钉住，`Ctrl+S` 保存 PNG。右键逐步退回。`Esc` 会先取消文字输入或收起调色板，再按可取消截图。 |

单屏裁剪保留原始像素。跨屏选区按涉及屏幕中的最高像素密度拼接，低密度区域会重采样，屏幕之间的空隙保持透明。Windows 版统一使用系统 DPI，因此界面在不同缩放比例的屏幕上看起来可能大小不一。受系统保护的内容可能显示为空白。

## 全局快捷键

**全局快捷键默认关闭。** 从控制台进入 **偏好设置 → 全局快捷键**，也可以运行 `snappin shortcuts`。设置页提供[深色](docs/images/global-shortcuts.png)和[浅色](docs/images/global-shortcuts-light.png)两种外观。

1. 选择 **推荐键位** 或 **F1 / F3 方案**。要自定义，点击右侧键位框后按下组合键。字母和数字需搭配 `Ctrl`、`Alt` 或 `Super`。按 `Esc` 取消录入，按退格键 `Backspace` 清除。15 秒内没有完成录入会自动取消。
2. 点击 **检查并启用**，核对按键与文件路径，再点 **确认启用**。全局按键可能占用其他应用的同名按键，例如 `F1` 帮助和 `F3` 查找。
3. 修改键位时点 **检查更改 → 应用更改**，移除所有绑定时点 **停用 → 确认停用**。确认后，[控制台首页会显示已生效的键位](docs/images/control-custom.png)。

| 操作 | 推荐键位 | F1 / F3 方案 |
| --- | --- | --- |
| 截取屏幕 | `Ctrl+Alt+A` | `F1` |
| 剪贴板钉图 | `Ctrl+Alt+V` | `F3` |
| 显示或隐藏全部 | `Ctrl+Alt+H` | `Shift+F3` |
| 找回全部钉图 | 未设置 | `Ctrl+Shift+F3` |
| 打开控制台 | `Ctrl+Alt+P` | `Super+F3` |
| 解除鼠标穿透 | 未设置 | 未设置 |

**Windows 和 macOS** 只在 SnapPin 运行时注册全局快捷键。退出后释放，下次启动时从 `hotkeys.json` 恢复。如果更改失败，程序会保留原设置。`Super` 在 Windows 上是 `Win`，在 Mac 上是 `Cmd`。录入 Mac 全局键位时，`Alt` 对应 Option，`Ctrl` 仍指 Control。

**niri** 在 SnapPin 退出后仍能通过快捷键启动它。启用前请核对程序路径，移动或卸载程序前请先停用绑定。

<details>
<summary>niri 配置改动与冲突检查</summary>

SnapPin 会检查 niri 主配置和引用的文件，在应用改动前运行 `niri validate`。默认主配置为 `$XDG_CONFIG_HOME/niri/config.kdl`，通常是 `~/.config/niri/config.kdl`。如果使用 `niri -c` 指定了其他文件，请在启动 SnapPin 时将 `NIRI_CONFIG` 设为同一个绝对路径。

首次启用时，SnapPin 在主配置同目录保留一份 `config.kdl.snappin.bak` 备份，写入 `snappin-hotkeys.kdl`，并在主配置开头增加一行可选引用。已有备份不会被覆盖。后续改键只更新快捷键文件。停用会移除引用和托管文件，保留备份和其他编辑。

如果主配置是软链接或硬链接，或托管文件已被手动修改，请先检查文件再重试。可以用 `snappin shortcuts-check Print Super+Shift+S` 只读检查键位。希望手动配置的用户可以参考 [niri 绑定示例](assets/niri.kdl)，注意避免重复绑定。

</details>

## 文件与隐私

- **已保存的图片** 默认放在系统图片目录下的 `SnapPin` 文件夹中。系统未指定图片目录时，使用 `~/Pictures/SnapPin`。点击 **保存目录** 打开文件夹，在偏好设置中可以更换目录。PNG 按时间命名，重名时会追加序号。SnapPin 不会定期删除这些文件。
- **钉图和最近截图** 保存在内存中，退出后清空。关闭 **截图历史** 会立即清空历史记录，已钉住的图片仍保留在屏幕上。历史最多保留 16 张图，合计不超过 192 MiB。
- **屏幕和剪贴板内容** 只在你触发截图或粘贴时读取。SnapPin 在本机处理这些数据，不上传图片、文字或窗口信息。系统剪贴板管理器可能会另外保留副本。

开机自启动状态从系统读取。其他偏好设置写入以下目录中的 `settings.json`。Windows 和 macOS 的 `hotkeys.json` 也放在同一目录。

| 系统 | 设置目录 |
| --- | --- |
| Windows | `%APPDATA%\snappin` |
| macOS | `~/Library/Application Support/snappin` |
| Linux | `$XDG_CONFIG_HOME/snappin`，通常为 `~/.config/snappin` |

启动新进程前，可将 `SNAPPIN_SAVE_DIR` 设为绝对路径来更改默认保存目录。偏好设置中选择的目录优先。设置 `SNAPPIN_NO_TRAY=1` 可禁用托盘或菜单栏图标。

<details>
<summary>图片格式与容量限制</summary>

支持打开 PNG、JPEG、WebP、BMP 和 GIF 静态帧，保存格式为 PNG。单个输入文件最大 128 MiB。单张图每边最多 32,768 像素，总计最多 50,331,648 像素。一次会话最多保留 48 张钉图，按未压缩的 RGBA 数据计算，合计上限为 512 MiB。历史记录、显示纹理和导出时的临时缓冲区另占内存。

</details>

## 命令行

程序已经运行时，再次执行操作命令会将请求转交给已有实例。下表假设 `snappin` 位于 `PATH` 中。使用解压后的程序时，Windows PowerShell 中写作 `.\SnapPin.exe`，Linux 中写作 `./snappin`。Mac 上使用 `/Applications/SnapPin.app/Contents/MacOS/snappin`。

| 命令 | 作用 |
| --- | --- |
| `snappin` 或 `snappin hub` | 打开控制台。 |
| `snappin snip` | 开始截图。 |
| `snappin paste` | 优先钉住剪贴板图片，也支持纯文字和 `#ABC`、`#8581BD`、`rgb(133, 129, 189)` 等色值。 |
| `snappin pin "reference image.png"` | 钉住本地图片。 |
| `snappin toggle` | 有钉图可见时全部隐藏，否则全部显示。 |
| `snappin restore` | 找回全部钉图并解除鼠标穿透。 |
| `snappin unlock` | 只解除鼠标穿透，隐藏的钉图仍保持隐藏。 |
| `snappin shortcuts` | 打开全局快捷键设置。 |
| `snappin shortcuts-check [keys…]` | 只读检查已保存的快捷键和给定键位的格式。在 niri 中还会检查配置冲突。 |
| `snappin daemon` | 启动后在后台等待命令，不弹出控制台。 |
| `snappin doctor` | 检查显示器和平台能力，不抓取屏幕像素，也不读取剪贴板内容。 |
| `snappin quit` | 等待已提交的文件操作完成后退出。 |
| `snappin --help` 或 `snappin --version` | 输出帮助或版本号。 |

## 从源码构建

使用 **Rust 1.95 或更新版本**，在项目根目录执行命令。打包是可选步骤。脚本会将发行包和对应的 `.sha256` 校验文件放进 `dist/`。Windows 和 macOS 打包还需要 Python 3.9 或更新版本。

### Windows

安装 x64 MSVC Rust 工具链、Visual Studio C++ 构建工具和 Windows SDK。在 PowerShell 中构建并启动程序。

```powershell
cargo build --release --locked
.\target\release\snappin.exe
```

运行 `py -3 scripts/package-desktop.py windows` 可生成 `SnapPin-0.6.0-windows-x86_64.zip`。如果使用 MinGW-w64，配置好 `x86_64-pc-windows-gnu` Rust 目标、链接器和 `windres`，再运行 `python3 scripts/package-desktop.py windows-gnu`。

### macOS

安装 Xcode 命令行工具和 macOS 14 或更新的 SDK。要在当前 Mac 上构建并运行程序，执行以下命令。

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo run --release --locked -- hub
```

要生成兼容 Apple 芯片和 Intel 的 `SnapPin-0.6.0-macos-universal.zip`，先安装两种 Rust 目标，再运行打包脚本。脚本用 `lipo` 合并可执行文件，再用 `codesign` 添加并验证临时签名。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 scripts/package-desktop.py macos
```

### Linux 与 Wayland

需要 C 编译工具链、`pkg-config`、Wayland 客户端和 EGL 库、libxkbcommon，以及支持 OpenGL ES 3 的 EGL 驱动。程序内置了中文界面所需的精简字体。需要中文便签和文字标注时，建议安装 `fc-match` 和完整中文字体。Arch Linux 和 CachyOS 对应的常用软件包有 `base-devel`、`wayland`、`libxkbcommon`、`libglvnd`、`fontconfig` 和 `noto-fonts-cjk`。

```sh
cargo build --release --locked
./target/release/snappin doctor
./target/release/snappin
```

合成器需要支持 Layer Shell、wlr-screencopy、viewporter 和 `wl_shm`。剪贴板功能还需要 ext 或 wlr data control。Linux 版通过 niri IPC 识别窗口。文件选择器优先使用 XDG Desktop Portal，缺少服务时可用 Zenity 回退。打开保存目录需要 `xdg-open`。当前不支持 X11。

运行 `./scripts/package.sh` 可生成发行包，在 x86_64 上文件名为 `SnapPin-0.6.0-linux-x86_64.tar.gz`。可在完成发布构建的源码目录或解压后的发行包目录中安装。先预览目标路径，再执行安装。

```sh
./scripts/install.sh --dry-run
./scripts/install.sh
```

安装脚本将可执行文件、菜单入口、图标和 [niri 绑定示例](assets/niri.kdl) 放到 `~/.local` 下，保留原有快捷键和登录启动设置。用 `--prefix /absolute/path` 指定其他安装位置，更新已有文件时可加 `--force`。卸载前先关闭开机自启动并停用程序管理的 niri 快捷键，再按相同安装前缀下 `--dry-run` 列出的路径移除这四个文件。

## 项目说明

0.6.0 暂不支持滚动长截图、OCR、HDR 色彩管理和跨重启恢复钉图。更多信息见[桌面版快速上手](docs/DESKTOP.md)、[调研与实现计划](docs/PLAN.md)和[验证记录](docs/TESTING.md)。

Windows 和 macOS 内置一份 Noto Sans CJK SC 界面字体子集，遵循 [SIL 开源字体许可证](assets/FONT-LICENSE.txt)。正常构建直接使用仓库中的资源。维护者可在 Linux 上运行 `scripts/desktop-icons.sh` 和 `scripts/subset-font.sh` 重新生成图标和字体子集。
