# SnapPin

**SnapPin 0.3.0** 是用 Rust 和 egui 为 **niri / Wayland** 制作的截图与钉图工具。支持冻结画面、框选标注、取色、多张置顶钉图和自定义全局快捷键。

![深色控制台，两个主要操作分别使用银色取景框和图钉](docs/images/control.png)

点击控制台右上角的太阳或月亮，可切换深色与[浅色外观](docs/images/control-light.png)。控制台、工具栏、钉图菜单和托盘使用黑白银配色。截图、色卡、取色结果与标注保留原色。

## 第一次使用

在 niri 会话里，从项目根目录运行下面的命令。若使用解压后的发行包，将 `./target/release/snappin` 换成 `./snappin`。

```sh
./target/release/snappin doctor
./target/release/snappin
```

1. 在控制台点 **截取屏幕**，或在控制台有焦点时按 **F1**。拖动鼠标框选。niri 能提供窗口位置时，也可以单击选中窗口所在的屏幕区域。
2. 按 **Ctrl+T** 将选区原地钉住。需要分享时按 **Ctrl+C** 复制或 **Ctrl+S** 快速保存。**Esc** 可取消当前操作。
3. 把图片、色值或文字复制到剪贴板，再点 **剪贴板钉图** 或在控制台按 **F3**。也可以点 **打开图片** 选择本地文件。
4. 移动鼠标到钉图上可看到操作条。拖动移动，滚轮缩放，按住 Ctrl 滚动调整不透明度。右键查看更多操作。需要键盘操作时先单击钉图。

首次启动的进程持续运行，收起控制台后仍可提供剪贴板内容和钉图。再次执行同一命令会唤回控制台。退出请用控制台右下角电源按钮、托盘菜单或另一个终端里的 `./target/release/snappin quit`。**未配置桌面绑定时，F1 / F3 只在 SnapPin 获得键盘焦点时生效。**

启用全局快捷键后，首页会显示[当前绑定的键位](docs/images/control-custom.png)。将鼠标停在键位上可同时查看控制台内的按键。尚未确认的改动不会出现在首页。

## 在程序里设置全局快捷键

打开 **控制台 → 偏好设置 → 全局快捷键**，也可以从快捷键帮助页、托盘菜单或以下命令进入。界面预览有[深色](docs/images/global-shortcuts.png)和[浅色](docs/images/global-shortcuts-light.png)两种外观。

```sh
./target/release/snappin shortcuts
```

![在 niri 中录入全局快捷键的设置页](docs/images/global-shortcuts.png)

1. 选择 **推荐键位** 或 **F1 / F3 方案**，也可以点任意一行右侧的键位，按下自己喜欢的组合。普通字母或数字要搭配 Ctrl、Alt 或 Super。按 Esc 取消，退格或点右侧 × 清除，15 秒未完成会自动取消。
2. 软件会标出重复的键位和 niri 配置中已占用的按键。按键录入期间仅临时请求桌面暂停快捷键，系统保留键可能仍然生效。全局绑定可能占用其他程序的同名按键，例如 F1 帮助和 F3 查找。
3. 点 **检查并启用**，核对键位、配置文件和启动程序的绝对路径，点 **确认启用**。切换到其他应用后直接按键即可。要修改已启用的键位，点 **检查更改 → 应用更改**。要移除绑定，点 **停用 → 确认停用**。

| 操作 | 推荐键位 | F1 / F3 方案 |
| --- | --- | --- |
| 截取屏幕 | Ctrl+Alt+A | F1 |
| 剪贴板钉图 | Ctrl+Alt+V | F3 |
| 显示或隐藏全部 | Ctrl+Alt+H | Shift+F3 |
| 找回全部钉图 | 可自选 | Ctrl+Shift+F3 |
| 打开控制台 | Ctrl+Alt+P | Super+F3 |
| 解除鼠标穿透 | 可自选 | 可自选 |

**默认不启用。** 打开设置、录入、查看确认页和安装均不会更改桌面绑定。确认启用后，niri 会热重载配置，退出 SnapPin 后按键仍能重新启动它。移动程序或卸载前建议先停用。若已移动，用新位置的程序重新启动并在设置中检查、应用新路径。

### 配置改动与故障排查

- 本版使用 niri 的 [include 与自动重载](https://niri-wm.github.io/niri/Configuration%3A-Include.html)，在 niri 26.04 实测。主配置默认是 `$XDG_CONFIG_HOME/niri/config.kdl`，通常为 `~/.config/niri/config.kdl`。若用 `niri -c` 指定了其他文件，请在启动 SnapPin 进程时设置相同的 `NIRI_CONFIG` 绝对路径，在确认页检查是否一致。
- 首次启用前，SnapPin 在主配置同目录保留 `config.kdl.snappin.bak`，已有备份会保留。它创建 `snappin-hotkeys.kdl`，仅在主配置开头增加一行可选引用。后续改键只更新单独的文件。停用会移除这行引用及对应文件，保留备份和你的其他编辑。
- 写入前会再次检查冲突，并调用 `niri validate` 验证候选配置。遇到主配置是软链接、硬链接或托管文件已被手动修改时会停止。请先检查文件，再点 **重新检测**。手动维护配置可参考 [按键示例](assets/niri.kdl)，避免与程序管理的绑定重复。
- 检查范围包括主配置和递归引用文件。`Mod` 按 Super 和 Alt 两种可能检查。不会检查每个应用内部的快捷键。可用 `./target/release/snappin shortcuts-check Print Super+Shift+S` 只读检查键位。

## 钉图与管理

![同一桌面上的截图、色卡和中文便签](docs/images/pins.png)

| 操作 | 方法 |
| --- | --- |
| 移动、微调位置 | 鼠标拖动，或方向键移动一个逻辑点，Shift 加速 |
| 缩放、调整透明度 | 滚轮 / Ctrl + 滚轮，也可用 `+` 和 `-`，按住 Ctrl 调透明度 |
| 重置大小与透明度 | `0`，过大的图片会缩到屏内 |
| 切换缩略图 | 中键，或 Shift + 双击 |
| 旋转和翻转 | `1` 逆时针，`2` 顺时针，`3` 水平翻转，`4` 垂直翻转 |
| 继续编辑 | 空格进入标注，Enter 或“应用”更新原钉图，Esc 放弃修改 |
| 复制、保存、取色 | Ctrl+C、Ctrl+S、`C`。透明度、缩放和阴影不会进入导出图片 |
| 隐藏 | 双击、Esc 或 Ctrl+W。在控制台的“钉图管理”中重新显示 |
| 鼠标穿透 | `X`。穿透后可直接点击下层程序，用“钉图管理”或 `snappin unlock` 解除 |
| 找回、移除 | `snappin restore` 找回所有钉图并解除穿透。Delete 移除当前钉图，磁盘图片不受影响 |

图片钉住后，切换 niri 工作区时仍可对照。[右键菜单](docs/images/menu-light.png)可调整透明度、旋转、翻转或移除钉图。再截图会暂时收起 SnapPin 自己的浮层，避免把钉图、控制台和提示一起截进新图。钉图可以重复标注，每次应用会合成为新的像素图。已应用的标注在下次编辑时属于底图。

## 截图与标注

![用箭头、序号和文字标注截图，选区下方是工具栏和颜色面板](docs/images/capture.png)

选区使用黑白双线，便于在深浅背景上找到边界。切换[浅色工具栏](docs/images/capture-light.png)后，选中的工具以黑底白色图标显示。

| 操作 | 方法 |
| --- | --- |
| 建立选区 | 拖动框选，按 Shift 拖动可保持正方形。单击可选可见窗口矩形或整屏 |
| 截全屏 | Ctrl+A 选光标所在屏幕，Ctrl+Shift+A 选所有输出 |
| 调整选区 | `V` 切回选择工具。拖动内部或八个调节点，方向键移动，Shift + 方向键调右下边界，Ctrl 加速 |
| 工具栏遮住画面 | 选区建立后按住空格临时隐藏边框与工具栏，松开恢复。此时仍能用鼠标标注 |
| 取色 | 在截图画面上按 `C` 复制原始像素的 `#RRGGBB`，完成并退出选区 |
| 形状 | `R` 矩形、`O` 椭圆、`L` 直线、`A` 箭头。Shift 约束为正方形、圆形或 45° 的倍数 |
| 画笔与文字 | `P` 画笔、`H` 荧光笔、`N` 序号、`T` 文字。单击输入，Shift+Enter 换行，Enter 确认，支持 Ctrl+V 粘贴文字 |
| 隐去内容 | `M` 马赛克、`B` 模糊、`D` 实心遮挡。处理敏感信息建议用实心遮挡并检查导出结果 |
| 修改样式 | Tab 展开颜色和粗细，绘制工具下滚轮微调粗细 |
| 撤销、重做 | `E` 单击擦除标注，Ctrl+Z 撤销，Ctrl+Y 或 Ctrl+Shift+Z 重做 |
| 完成 | Ctrl+C 或 Enter 复制，Ctrl+T 或中键钉住，Ctrl+S 保存 PNG。选择工具下双击选区也可复制 |
| 返回和取消 | 右键逐步退回选择。Esc 先取消输入或关闭调色板，再按可退出 |

![像素放大镜显示屏内坐标及十六进制颜色](docs/images/magnifier.png)

单屏裁剪保留原始像素。跨屏时按相交屏幕中的最高像素密度拼接，低密度区域会重采样，桌面布局中的空隙透明。窗口识别使用可见桌面上的矩形，叠在上面的其他窗口也可能进入图片。需要精确裁切时请手动调整。

## 命令与托盘

同一 Wayland 会话只运行一个实例。支持 StatusNotifierItem 的面板会显示托盘图标，主操作打开控制台，次操作从剪贴板钉图。没有托盘也可使用全部命令。表中省略了可执行文件路径。

| 命令 | 作用 |
| --- | --- |
| `snappin` 或 `snappin hub` | 打开控制台 |
| `snappin shortcuts` | 打开全局快捷键设置 |
| `snappin shortcuts-check [组合键…]` | 只读检查当前状态、预设方案和指定键位的冲突 |
| `snappin snip` | 直接进入截图 |
| `snappin paste` | 剪贴板钉图，优先使用图片，支持文字和 `#ABC`、`#AABBCC`、`rgb(10, 20, 30)` 色值 |
| `snappin pin "/路径/图片.png"` | 在当前屏幕钉住本地图片 |
| `snappin toggle` | 全部隐藏或全部显示 |
| `snappin restore` | 找回隐藏、移出屏幕或穿透的钉图 |
| `snappin unlock` | 只解除穿透 |
| `snappin daemon` | 启动后等待命令，不弹出控制台。进程仍占用当前终端 |
| `snappin doctor` | 探测 Wayland 协议、输出数量和 EGL 能力，不抓屏、不读剪贴板 |
| `snappin quit` | 等已提交的文件任务结束后退出，释放内存历史与钉图 |

![浅色快捷键面板](docs/images/shortcuts.png)

## 保存、设置与隐私

- 保存目录默认为系统图片目录下的 `SnapPin`。若未配置系统图片目录，则使用 `~/Pictures/SnapPin`。控制台底部可以打开目录，在“偏好设置”底部可更改或重置路径。PNG 使用带毫秒的文件名，同名时加序号，写入完成后才发布。
- 设置在做出更改后写入 `$XDG_CONFIG_HOME/snappin/settings.json`，通常为 `~/.config/snappin/settings.json`。新进程启动时可指定 `SNAPPIN_SAVE_DIR` 的绝对路径，偏好设置里选择的目录优先。设置 `SNAPPIN_NO_TRAY=1` 可以禁用托盘。
- 仅在用户触发截图或粘贴时读取对应内容。程序不上传图片、文字或窗口信息。最近截图仅在进程内保留，最多 16 条、合计 192 MiB。关闭历史会清空现有记录。单独保存的文件、已经钉住的图片和系统剪贴板独立管理。
- 支持 PNG、JPEG、WebP、BMP、GIF 静态帧。单个输入文件最多 128 MiB，单张图最大边长 32768 像素、总计 48 × 1024² 像素。最多 48 张钉图，按每张未压缩 RGBA 大小合计上限 512 MiB。显存、历史、导出时的临时缓冲另计。
- 退出后，未保存的钉图和会话历史不再保留。系统剪贴板管理器可能另外保存复制内容。没有管理器时，退出可能使刚复制的内容失效。

## 构建与可选安装

需要 Linux、Rust 1.95 或更新版本、C 编译工具链和 pkg-config。运行需要 libwayland-client、libwayland-egl、libxkbcommon、EGL / OpenGL ES 3 及支持透明浮层的桌面。中文界面需要 `fc-match` 和中文字体。CachyOS / Arch 对应的常用软件包有 `base-devel`、`wayland`、`libxkbcommon`、`libglvnd`、`fontconfig`、`noto-fonts-cjk`，另需与显卡匹配的 EGL 驱动。

- 目标桌面需公告 Layer Shell、wlr-screencopy、viewporter 和 wl_shm。剪贴板功能需 ext 或 wlr data control。niri 窗口识别使用它提供的 IPC，中文输入使用 text-input-v3。
- 原生文件选择器优先使用 XDG Desktop Portal，缺少服务时可用 Zenity 回退。`xdg-open` 用来打开保存目录。运行截图和钉图本身无需 grim、wl-copy 或 wtype。
- 项目已锁定依赖。下面的构建和打包均在项目中进行。

```sh
cargo build --release --locked
./target/release/snappin --help
./scripts/package.sh
```

打包后，`dist/` 内有 tar.gz 和同名 SHA-256 校验文件。解压即可从包目录执行 `./snappin`。可选安装脚本在源码和发行包里均可使用。先预览将要写入的位置。

```sh
./scripts/install.sh --dry-run
```

实际运行 `./scripts/install.sh` 会把二进制、菜单入口、图标和键位示例安装到 `~/.local` 下。支持 `--prefix /绝对路径`，同名普通文件默认拒绝覆盖，更新时可显式加入 `--force`。卸载时可根据相同前缀的 `--dry-run` 输出移除这四个文件，个人设置和已保存图片可自行保留。

## 版本范围

首版目标为 niri / Wayland。已用嵌套 niri 及无显示器 Sway 做集成验证。其他合成器、Windows、macOS 和 X11 暂未作为支持平台。滚动长截图、OCR、HDR 色彩管理、跨重启恢复和独立矢量对象编辑留待后续。具体取舍见 [调研与实施计划](docs/PLAN.md)，测试证据及复现方法见 [验证记录](docs/TESTING.md)。
