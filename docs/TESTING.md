# SnapPin 0.6.0 验证记录

2026-12-31，在 CachyOS / Linux x86_64 上使用 Rust 1.97.0、egui 0.38.1、niri 26.04 和 Sway 1.12。源代码中的测试用例可以单独复现。构建、运行、安装方式见 [README](../README.md)。

## 跨平台验证范围

| 目标 | 已完成 | 还需要的环境 |
| --- | --- | --- |
| Linux x86_64 | 38 项单元测试、1 项命令行语言测试和 20 项隔离桌面测试通过 | 物理多显示器、真实桌面面板和输入法 |
| Windows x64 | GNU、MSVC 两个目标通过静态检查。GNU 发布版在 Wine 11.23 运行，28 项单元测试通过，含单独启用的全局热键冲突测试。另有完整桌面操作测试 | Windows 10 / 11 本机，多屏缩放、系统托盘、中文输入法、系统保留键和受保护窗口 |
| macOS 14+ | arm64 和 x86_64 的发布程序与单元测试都成功编译、链接。Universal 包已解压核对，可执行权限、架构、最低系统版本、图标及签名摘要均已检查 | 尚未在 Mac 上运行，包括单元测试。仍需实机确认系统签名检查、首次录屏授权、Retina、空间切换和菜单栏操作 |

所有目标均通过 `cargo clippy --all-targets -- -D warnings`。测试运行于 Linux，Wine 无法覆盖所有 Windows 窗口管理行为。Mac 使用临时签名，未用 Developer ID 签名、未提交 Apple 公证。核对签名中的文件摘要只能检查包内数据一致性。

## 开机自启动

- Linux 单元测试覆盖仅读取、创建、移除、旧路径、非法路径、非可执行文件、符号链接、硬链接、外部编辑和过期请求。首次打开设置不创建启动目录。切换登录项时不写入其他偏好。
- 在私有 niri 会话中，从带中文、空格和括号的路径启动，用真实鼠标事件切换开关。`desktop-file-validate` 检查生成文件，`gio launch` 启动它，确认后台进程创建控制套接字且画面保持原样。再唤出控制台，检查状态、关闭、模拟外部修改和重新检测。另在临时目录用本机 `systemd-xdg-autostart-generator` 核对同格式入口生成的服务和带引号的程序路径。没有注销或重启真实桌面。
- Windows 单元测试覆盖命令行引号、Unicode、长度、类型和同名自定义命令。Wine 验证当前用户 Run 值、开关往返、系统禁用标记和外部修改保护。在临时用户环境中通过 `wineboot` 模拟登录，检查进程及控制台可见性。仍需在 Windows 实机注销重登，并检查任务管理器和“启动应用”设置。
- Mac 需在“应用程序”中运行签名后的 `SnapPin.app`，启用登录项，检查系统允许和拒绝时的状态。注销重登后应只有菜单栏图标。打开控制台，钉一张图，关闭开关后钉图应保留。再次登录应不再自动运行，手动打开应用应正常显示控制台。

## 语言切换

- 系统语言测试覆盖 `zh_CN.UTF-8`、`zh-Hans-CN`、`zh-Hant-TW`、`en_US`、语言优先级列表、缺失和不支持的语言。旧设置和未知语言值都使用跟随系统，保留其他偏好。
- 在 Linux 上，`cli_language_uses_system_preferences_and_saved_overrides` 使用临时配置和独立的 `LANG`、`LC_MESSAGES`、`LANGUAGE` 环境，核对命令行帮助和手动选择的优先级。这项测试不需要图形会话。
- 校验内置字体覆盖语言选择器和中英文词表中的汉字及中文标点。在没有系统中文字体的 Wine 测试环境中，核对偏好设置的中英文画面。
- niri 快捷键文件保留生成时的语言。读取时接受两种语言的完整原始输出，替换一项标题或修改命令仍会触发外部修改保护。
- Windows 和 macOS 实机还需测试系统首选语言变更，核对系统托盘或菜单栏文字是否同步，检查本机文件对话框及权限提示。操作系统提供的标准按钮和错误详情可能保持系统语言。

## Windows 桌面测试

`tests/windows-wine.sh` 从 Linux 启动独立 Xvfb、合成器和临时 Wine 用户目录，测试结束后清理。需要 bash、Wine、xvfb-run、xauth、xrandr、xcompmgr、xwininfo、xdotool、xclip、rsvg-convert、ImageMagick 7 和 GNU coreutils。传入已经解压的 EXE 路径即可。

```sh
tests/windows-wine.sh /path/to/SnapPin.exe
```

1. 运行 `doctor` 与 `shortcuts-check`，启动控制台。依次选简体中文、English 和跟随系统。检查每次写入的语言字段，并用第二个进程读取中英文帮助。打开和关闭登录项，核对当前 Wine 用户的启动命令。录入 F7，检查确认前无按键文件，确认后退出，模拟登录，由 Wine 运行启动项。检查后台进程已启动且未显示控制台，然后唤出控制台，模拟系统禁用并移除启动项。
2. 在记事本上按 F7，框选 586 × 382 像素，标注箭头，原地钉住并保存。检查图片尺寸和红色像素。用第二个命令行实例隐藏、恢复钉图。
3. 按 X 后点击钉图覆盖的位置，向下层记事本输入文字并复制，验证剪贴板内容。解除穿透后移除钉图，确认保存过的文件仍在。
4. 从含中文和空格的路径打开 660 × 354 像素的半透明图片，经复制、移除、从剪贴板钉回、保存后逐像素与原图对照。退出并再次模拟登录，确认不再自启动。

Windows 上的 `cargo test --release --locked --bin snappin` 默认跳过真正注册按键的测试。在隔离账户下使用 `-- --include-ignored --test-threads=1` 可同时验证热键注册冲突时保留旧键位、不覆盖文件并释放临时注册。

## macOS 构建与待验收项目

在 Linux 构建机上用 macOS 14.5 SDK 的链接接口生成两个 Mach-O，用 `llvm-lipo` 合并，`rcodesign` 生成临时签名。解压后分别检查两个架构的运行依赖来自系统目录、最低部署目标为 14.0，核对可执行文件分页 SHA-256、Info.plist、签名要求、CodeResources、图标和字体许可。没有将 SDK 或交叉工具打入包中。

在 Mac 本机可按以下步骤核验。单元测试包含 Core Graphics 图像的上下方向、通道顺序、透明度，以及 Command 与 Control 不混用等检查。

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo test --release --locked --bin snappin
app=/Applications/SnapPin.app
codesign --verify --strict --verbose=2 "$app"
lipo -archs "$app/Contents/MacOS/snappin"
plutil -lint "$app/Contents/Info.plist"
"$app/Contents/MacOS/snappin" doctor
```

从 Finder 打开应用，先试本地文件钉图，确认未请求录屏。首次截图先拒绝授权并检查提示，再通过系统设置允许、按提示重启，重复截图、标注和剪贴板操作。还需在 Retina 与外接显示器上核对跨屏选区、缩放、窗口吸附、穿透及解除、菜单栏唤回和切换全屏空间。单击应用内快捷键设置后确认自定义键位，测试其他应用前台触发、退出释放与重新启动恢复。

## Linux 测试边界

- **真实用户会话**　`doctor` 检查输出、协议和 EGL，确认支持 Layer Shell v5、wlr-screencopy v3、viewporter、xdg-output v3、两种 data control、text-input-v3 和快捷键抑制协议。未发现 `xx_hotkey_manager_v1`。中文字体可用，最大纹理边长 32768。`shortcuts-check` 只读核对已启用的键位与启动程序。没有读取真实桌面像素、剪贴板或向真实桌面注入输入。没有安装、改键位或更改自启动。
- **隔离桌面**　在临时运行目录用 Sway headless 创建虚拟输出，部分用例再嵌套启动 niri。使用 Mesa 软件渲染。每个测试有自己的 HOME、Wayland 套接字、剪贴板、设置和保存目录。托盘测试单独启动私有 D-Bus。屏幕内容由测试图片和测试应用构成。用虚拟鼠标及 wtype 驱动操作，用 grim 独立读取合成器画面，再与 PNG、剪贴板和钉图像素对照。
- **仍需实机体验的部分**　实际多显示器间的硬件刷新与色彩一致性、专有显卡驱动、真实输入法候选框和桌面面板的托盘布局。文件选择实测使用 Zenity 回退，系统 Portal 对话框由桌面服务决定。未通过真实设备验证硬件热插拔。不能用软件渲染的测试耗时推算物理机帧率。

## Linux 结果

38 项单元测试覆盖坐标与跨屏裁剪、单像素微调、标注和透明像素、颜色解析、8 / 10 位缓冲区、旋转、钉图缩放与找回、历史容量、单实例、无损读写、快捷键录入与冲突、KDL 引用和文件归属等。0.4.0 新增的两项软件渲染检查覆盖三角形接缝、裁剪、纹理释放和多个重叠输入区域的透明合成。0.3.0 的四项新增检查如下。

- 深浅主题的文字、次要说明、线条图标和开关都检查对比度。主操作文字至少 7∶1，次要文字至少 4.5∶1。
- 三张内置图标逐像素检查红、绿、蓝三通道相等，确认背景透明、主体可见。
- 首页只显示属于当前程序且没有冲突的已启用快捷键，丢弃未保存的草稿不会改变首页提示。
- 快速重启时，旧进程可能先移除套接字再释放锁。模拟这个时间差，确认新进程能接管会话。修复后将发布构建的整套单元测试重复运行 32 次，全部通过。

20 项桌面集成测试在发布构建上全部通过。它们默认标为 ignored，发布验证单独启用并按顺序执行。测试文件为 `tests/wayland.rs`。

| 实测用例 | 检查内容 |
| --- | --- |
| `mixed_dpi_and_negative_origin` | 负原点双屏，125% 和 100% 下的框选分别输出 500 × 300、300 × 210。跨屏输出 500 × 500 |
| `workstation_three_outputs` | 复现初次调研时的屏幕尺寸与密度。3840 × 2160 在 125%，3440 × 1440 和 2560 × 1440 在 100%。全选得到 11340 × 2160，逐个检查接缝与高度差处的 alpha |
| `rotated_output_and_layout_change` | 普通、90°、180°、270° 以及对应四种镜像画面均与 grim 逐像素一致。采集中修改输出缩放后可重新截图与取消 |
| `small_display_uses_matching_hit_regions` | 480 × 360 上缩放后的控制台、语言选择器、开机自启动开关、两行工具条、按钮命中和导出尺寸 |
| `niri_capture_clipboard_and_pins` | 从控制台框选、复制、再次钉图、移动、缩放、隐藏显示、排除自身浮层、取色、文字与色卡、撤销重做、取消保留剪贴板 |
| `niri_smart_window_selection` | 单击浮动窗口，648 × 510 区域逐像素一致 |
| `niri_global_hotkeys` | 从偏好设置进入，录入 Print 提示冲突。验证取消和重复点击不会写入。以图片查看器为前台，验证 F7 截图和 F8 打开控制台。更新为 F9、停用、保留外部编辑及原始备份，验证每次热重载 |
| `niri_global_hotkey_presets` | 录入 Ctrl+Alt+A，实测推荐方案截图与钉图，再切换 F1 / F3 方案，检查旧钉图保留、全局隐藏以及第二次截图与钉图的像素 |
| `niri_global_hotkey_validation` | 指向临时自定义主配置，尝试应用 KDL 合法但 niri 无法接受的内容，再在确认前制造键位冲突，检查文件和备份均未改变 |
| `niri_home_shortcuts_after_restart` | 录入 Super+Shift+S 和 F3 后重启，核对[深色](images/control-custom.png)及[浅色](images/control-custom-light.png)首页键位。用两个全局按键截图和钉图，将剪贴板和钉图逐像素与原区域对照 |
| `niri_monochrome_themes` | 检查深浅控制台、偏好设置、帮助与快捷键页的中性色及主操作图标可见性，切换到浅色后实测放大镜、工具栏和钉图菜单 |
| `niri_pin_transforms_edit_and_passthrough` | 文件钉图、旋转翻转、透明度、穿透与解锁、拖动、编辑后应用、复制、隐藏和找回 |
| `niri_annotate_behind_toolbar` | 全屏时按住空格隐藏工具条，和未标注原图逐像素一致。工具条覆盖处可画实心遮挡并正常导出 |
| `niri_input_method_preedit_and_commit` | 私有会话的测试输入法发送预编辑和中文提交事件，结果与粘贴相同文字的 PNG 逐像素一致 |
| `niri_local_file_dialogs` | 打开带空格的路径、更换并重置保存目录、导出、取消文件选择返回控制台 |
| `save_failure_retains_editable_selection` | 用同名普通文件阻止输出目录创建，检查原文件未被覆盖，可以继续撤销、重试复制。中文标注提交保存后立即退出仍可读回完整图片 |
| `niri_language_preference_switches_live_and_survives_restart` | 以旧版设置启动，对比两种语言的标题像素，切换及重启后检查选择、其他偏好和 niri 配置。跟随系统时，改用中文语言环境重新启动 |
| `niri_start_at_login_is_quiet_reversible_and_respects_external_changes` | 在临时用户目录启用、通过桌面入口后台启动、重新打开控制台、取消自启动并核对外部编辑保护及 niri 配置 |
| `tray_on_private_bus` | 私有 D-Bus 上校验托盘菜单从中文切换到英文再恢复中文，主操作打开控制台、次操作从剪贴板钉色卡 |
| `niri_walkthrough` | 实操两个序号、中文标注、箭头、椭圆、调色板、多张钉图和主题切换。对照未遮挡钉图像素和剪贴板 |

## 从 Linux 源码复现

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
niri validate -c "$PWD/assets/niri.kdl"
desktop-file-validate assets/snappin.desktop
bash -n scripts/install.sh
bash -n scripts/package.sh
```

集成测试另需 Sway 及 swaymsg、niri、Mesa 软件渲染、grim、imv-wayland、wtype、wl-clipboard、rsvg-convert、zenity、dbus-daemon、gdbus、gio、desktop-file-validate、timeout 和中文字体。请在普通用户下运行。三屏样例需要额外内存，串行执行可避免为每个测试并发启动合成器。

```sh
cargo test --release --locked --test wayland -- --ignored --test-threads=1
```

全局快捷键测试把原始键码发给外层私有 Sway，内层 niri 通过 winit 收到按键，经过 niri 的全局绑定处理后才到达应用。所有配置改动限于临时目录。另用 0.1.0 驻留进程复测两套预设，确认新版设置关闭后旧进程和已有钉图仍可用。若保留了该版本，可以下列命令复现。

```sh
SNAPPIN_TEST_LEGACY=/absolute/path/to/v0.1.0/snappin cargo test --release --locked --test wayland niri_global_hotkey_presets -- --ignored
```

只重新生成 README 中的界面预览时，可在项目根目录执行以下命令。输出为合成器实拍画面的裁切，输入图为 `tests/landscape.svg`。

```sh
mkdir -p target/previews
SNAPPIN_TEST_OUT="$PWD/target/previews" cargo test --release --locked --test wayland niri_walkthrough -- --ignored
SNAPPIN_TEST_OUT="$PWD/target/previews" cargo test --release --locked --test wayland niri_monochrome_themes -- --ignored
SNAPPIN_TEST_OUT="$PWD/target/previews" cargo test --release --locked --test wayland niri_home_shortcuts_after_restart -- --ignored
```

其中 `niri_monochrome_themes` 生成的 `preferences-zh.png` 和 `preferences-en.png` 展示同一进程切换语言后的实际画面。修改词表后，运行 `scripts/subset-font.sh` 从本机的 Noto Sans CJK SC 重新生成界面字体，再运行单元测试检查缺字。

### 重新生成图标

仓库已有透明背景的 PNG，正常编译和运行无需安装 Blender。更改标志或两枚银色图标时，可在源码目录使用 librsvg 和 Blender 5.3 重新生成。

```sh
rsvg-convert -w 144 -h 144 assets/snappin.svg -o assets/tray.png
blender -b --factory-startup --python-exit-code 1 -P scripts/render-icons.py -- assets
cargo test --locked --bin snappin ui::theme::tests
```

### 打包与安装验证

运行 `scripts/package.sh` 后，在 `dist` 中校验 SHA-256 并将发行包解压到临时目录。对比包内二进制与构建产物，检查 `--version` 和 `doctor`。以临时 HOME 或自定义 `--prefix` 试装，校验菜单入口、图标、二进制和配置示例，并检查预览不写入、重复安装拒绝覆盖、显式更新可成功。安装脚本不负责启动进程或启用快捷键。
