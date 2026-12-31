# SnapPin 0.6.0 · Desktop / 桌面版

## Language · 界面语言

Open **Preferences → Language** using the sliders icon at the top right. Choose **Follow system** (default), **简体中文** or **English**. The interface and tray or menu bar update immediately. SnapPin remembers your choice. Chinese locales use Simplified Chinese. If no supported language matches, SnapPin uses English.

点击控制台右上角的调节图标，在 **偏好设置 → 语言** 中选择 **跟随系统**（默认）、**简体中文** 或 **English**。界面和托盘或菜单栏立即更新，重启后保留选择。各中文地区均显示简体中文，未匹配时使用英文。

## Start at login · 开机自启动

**Preferences → Start at login** is off by default. Enable it to run in the background at your next sign-in. If prompted, allow SnapPin in **Settings → Apps → Startup** on Windows or **System Settings → General → Login Items** on macOS. Use the packaged `SnapPin.app` on a Mac. Reopen Preferences to see changes made in system settings. Turn off this option before moving or uninstalling SnapPin.

**偏好设置 → 开机自启动** 默认关闭。启用后，下次登录桌面时 SnapPin 会在后台运行，不弹出控制台。若系统要求批准，请在 Windows 的 **设置 → 应用 → 启动** 或 Mac 的 **系统设置 → 通用 → 登录项** 中允许 SnapPin。Mac 请使用打包好的 `SnapPin.app`。重新打开偏好设置可刷新状态。移动或卸载前请先关闭此选项。关闭不会清空当前钉图或截图历史。

## Getting started

- **Windows 10 / 11, x64** — Extract the ZIP and launch **SnapPin.exe**. The app stays in the notification area. This portable build is unsigned.
- **macOS 14 or later, Apple silicon and Intel** — Move **SnapPin.app** to Applications and open it. On the first capture, allow screen recording in **System Settings → Privacy & Security** and reopen SnapPin if prompted. The app has an ad hoc signature and has not been notarized.
- Choose **Capture** and drag to select an area. Press `A` for an arrow or `T` for text. Press `Ctrl+T` to pin, `Ctrl+C` to copy or `Ctrl+S` to save a PNG. You can also use `Cmd` on Mac. **Pin clipboard** accepts images, text and colors.
- Drag a pin to move it, scroll to zoom, or hold `Ctrl` and scroll to change opacity. Right-click for more actions. Double-click to hide. Removing a pin leaves saved files intact.
- Open **Preferences → Global shortcuts** to review and enable system-wide keys. By default, `F1` and `F3` work inside the panel. Closing the panel keeps SnapPin running. Quitting from the tray or menu bar clears pins and session history.

## Windows 10 / 11（x64）

解压后双击 **SnapPin.exe**。图标出现在通知区域，可能收在折叠菜单内。再次启动会唤回已有控制台。此便携包没有 Authenticode 签名，请核对来源和校验值。程序使用普通用户权限，无需安装服务。

## macOS 14 或更新版本（Apple 芯片和 Intel）

把解压得到的 **SnapPin.app** 移入“应用程序”并打开。常驻入口在屏幕顶部菜单栏。这个构建使用本地临时签名，未使用 Developer ID 签名或提交 Apple 公证。来自网络的文件可能被系统拦截，也可以用源码在本机构建。

首次截屏时允许屏幕录制。若未授权，在“系统设置 → 隐私与安全性 → 屏幕录制”或“屏幕与系统音频录制”中允许 SnapPin，按系统提示退出并重新打开。程序只在请求截图时获取画面，打开本地图片和钉剪贴板内容无需录屏权限。重新签名或更换程序后，系统可能要求重新授权。

## 常用操作

- 点击 **截取屏幕**，拖动框选或单击选择识别到的窗口区域。按 `A` 画箭头、`R` 画矩形、`T` 加文字、`C` 取色。按 Esc 退回或取消。
- **Ctrl+T** 钉住选区、**Ctrl+C** 复制、**Ctrl+S** 保存 PNG、**Ctrl+Z** 撤销。Mac 上这些操作也可用 **Command** 代替 Ctrl。
- 点击 **剪贴板钉图** 可粘贴图片、文字或色值。也可以点击底部 **打开图片** 选择文件。
- 拖动钉图移动，滚轮或双指滚动缩放，按住 Ctrl 滚动调整透明度。右键打开菜单，空格重新编辑，双击隐藏，Delete 移除。Mac 也可用退格键移除。启用鼠标穿透后，从托盘或菜单栏选择 **解除鼠标穿透**。
- 关闭控制台后程序继续运行。点击托盘或菜单栏图标可以找回钉图、打开控制台或退出。退出会清空内存历史和未保存的钉图，移除钉图不会删除已保存的文件。
- 图片默认保存在系统图片目录下的 `SnapPin`，可在偏好设置中更改。屏幕受保护的内容可能显示为空白。

## 全局快捷键

在 **控制台 → 偏好设置 → 全局快捷键** 中选择方案或点按键框录入，点击 **检查并启用**，核对后点击 **确认启用**。默认没有全局绑定，F1 和 F3 是控制台内的按键。Mac 键盘可能需要按住 fn 才能使用功能键。

推荐使用 Ctrl+Alt+A 截图、Ctrl+Alt+V 钉剪贴板、Ctrl+Alt+H 显隐全部钉图、Ctrl+Alt+P 打开控制台。Mac 的 Alt 对应 Option，推荐组合中的 Ctrl 仍指 Control。全局按键仅在 SnapPin 运行时生效，退出自动释放，下一次启动会重新注册。系统拒绝注册时请换一个组合。

除系统管理的登录项外，其他偏好设置和已启用的按键分别在 `settings.json`、`hotkeys.json` 中。Windows 目录为 `%APPDATA%\snappin`，macOS 为 `~/Library/Application Support/snappin`。

## 命令行

Windows 可在 PowerShell 中运行 `.\SnapPin.exe doctor`，macOS 可运行 `/Applications/SnapPin.app/Contents/MacOS/snappin doctor`。支持 `hub`、`snip`、`paste`、`pin <图片路径>`、`toggle`、`restore`、`unlock`、`shortcuts`、`shortcuts-check`、`daemon`、`quit` 等命令。帮助可用 `--help` 查看。
