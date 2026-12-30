# SnapPin 调研与实现计划

调研基线为 2026-12-29，优先支持 niri / Wayland，界面使用 Rust + egui。先交付一个能在日常工作中反复使用的版本，再扩展其他桌面。当前交付进度、安装方式和实测边界见 [README](../README.md)。

## 1. 把高频操作做成短路径

[Snipaste 的产品说明](https://zh.snipaste.com/)、[基础操作](https://github.com/Snipaste/feedback/wiki/基础操作)、[内置快捷键](https://github.com/Snipaste/feedback/wiki/内置快捷键) 和 [常见问题](https://zh.snipaste.com/faq.html) 显示了三个可以独立使用的入口。截取后直接钉住，复制后随时贴回，以及对已经钉住的图继续操作。首版围绕这三条路径组织界面。视觉、图标和实现独立设计。

| 场景 | 首版目标 | 进一步演进 |
| --- | --- | --- |
| 临时对照 | 快捷唤起 → 框选 → Ctrl+T，就地钉住。可重复创建多张，拖动、滚轮缩放、调透明度、临时隐藏、恢复、穿透 | 分组、对齐吸附、切换工作区策略 |
| 分享一处细节 | 冻结多屏、选区调边、尺寸预览、放大镜、取色、画框、箭头、笔、文字、遮挡、撤销重做，复制或保存 PNG | 更多画笔、对象选择、样式预设、自动识别 UI 控件 |
| 重用已有内容 | 从剪贴板图片、纯文字、色值或本地文件生成钉图。钉图可再编辑、导出和收起 | 富文本清理、动图、拖放、可选持久化 |
| 管理 | 紧凑的中文控制台，最近内容、显示切换、快捷键提示、偏好、可选托盘和退出。隐藏与移除分开 | 可选择的会话恢复、历史分组 |
| 进阶 | CLI 触发以及本机能力诊断，针对 niri 特化 | [发布记录](https://zh.snipaste.com/download.html) 涉及 OCR、HDR 等功能，分别评估离线模型、色彩管理与性能，暂不列入首版承诺 |

**体验准则**　第一次启动能看到如何操作。日常快捷键可绕过主界面。框选前只展示指针附近的像素信息与简短提示，松手才出现操作条，尽量贴近选区且避让屏幕边缘。选区外压暗，原图不染色。钉图平时只露图本身和轻边界，悬停才显示控制。使用视觉分组和清晰的图形符号，给高频操作标注键位。常用操作可完全用键盘或鼠标完成。

## 2. 为什么先选原生 Wayland 后端

初次只读调研记录到 niri 26.04、Wayland 和三块输出。3840×2160 在 125% 下占 3072×1728 逻辑点，另外两块分别是 3440×1440 与 2560×1440，均为 100%。三屏合计约 64.6 MiB 的 8 位 RGBA 原始像素。全局逻辑宽 9072，合成一张统一放大的全屏纹理会浪费显存，还可能超过单纹理尺寸限制。应逐屏采集和上传，导出时只拼接交集。

| 调研结论 | 方案与验证依据 |
| --- | --- |
| egui 可独立集成 | 复用 [egui 输入、输出及绘制接口](https://docs.rs/egui/0.38.1/egui/#integrating-with-egui) 与 [egui_glow](https://docs.rs/egui_glow/0.38.1/egui_glow/)，用 EGL / GLES 共享渲染上下文。普通 [winit Wayland 窗口的定位和层级方法](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/linux/wayland/window/mod.rs) 无法落实这些操作。单靠 eframe 多视口无法保证在平铺桌面上精确钉图。 |
| 全屏浮层可只接收指定区域的输入 | [Layer Shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) 结合 [wl_surface.set_input_region](https://wayland.app/protocols/wayland#wl_surface:request:set_input_region) 和 [SCTK](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/wlr_layer/index.html)。截图时接收全屏输入。控制台或菜单展开时，其所在屏的空白点击用于收起界面。平时仅接收钉图及工具条区域的输入，穿透的钉图从输入区移除，保留独立恢复入口。 |
| 本机提供 zwlr_screencopy_manager_v1 v3、zwlr_layer_shell_v1 v5、wp_viewporter、zxdg_output_manager_v1 | 直接请求 [wlr-screencopy](https://wayland.app/protocols/wlr-screencopy-unstable-v1) 的共享内存帧。前往 [niri 实现](https://github.com/niri-wm/niri/blob/v26.04/src/protocols/screencopy.rs) 核对。抓取时只在内存中处理，避免借用系统剪贴板或按文件名轮询。将来增加 ext-image-copy-capture。本机未公告后者。 |
| 分数缩放 | [xdg-output](https://wayland.app/protocols/xdg-output-unstable-v1) 给出桌面逻辑位置与大小，[viewporter](https://wayland.app/protocols/viewporter) 负责映射缓冲区。用实际捕获尺寸校准，不能只读整数 scale。 |
| 快捷键 | [global-hotkey](https://docs.rs/global-hotkey/latest/global_hotkey/) 的 Linux 支持限于 X11。0.2.0 在 egui 中管理用户选定的 [niri 绑定](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html)，通过绝对路径与 `spawn` 调用同一程序，向当前会话进程发送命令。启用、更新和移除均独立确认。 |
| 剪贴板 | 本机公告 ext / wlr data control，用 [wl-clipboard-rs](https://docs.rs/wl-clipboard-rs/latest/wl_clipboard_rs/) 在用户触发时读取。应用保持运行以持续提供已复制的内容。 |
| 窗口区域 | [niri WindowLayout](https://docs.rs/niri-ipc/26.4.0/niri_ipc/struct.WindowLayout.html) 提供视图中的平铺位置、窗口偏移与窗口大小。按活动工作区和输出裁切，仅反序列化位置和状态字段。缺少位置时退回手动框选或选屏。可见屏幕截图不能恢复被遮挡的原窗口像素。 |
| 中文输入、文件与托盘 | 用 [text-input-v3](https://wayland.app/protocols/text-input-unstable-v3) 向输入法报告插入点，区分预编辑和上屏。用 [FileChooser Portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html) 选择图片与保存目录。用 [ksni](https://docs.rs/ksni/latest/ksni/) 发布 [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest-single/)，没有托盘的环境仍可用命令唤起。 |
| 兼容其他桌面 | [Screenshot Portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html) 可提供 URI，选择器和授权由桌面管理，无法保证静默冻结多屏。缺少 Layer Shell 时可改用普通图片窗并明确提示置顶限制。Windows 计划另接系统截图、窗口和热键 API，复用 Rust 文档、交互、egui 绘制与导出。 |

### 0.2.0 全局快捷键的实现选择

2026-12-30 实机核对结果为 niri 26.04，当前会话公告了录入时使用的快捷键抑制协议，没有公告 `xx_hotkey_manager_v1`。D-Bus 上能查询到 [GlobalShortcuts Portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html) 的版本，单凭这个响应无法确认桌面能交付按键事件。[niri 文档](https://niri-wm.github.io/niri/Global-Shortcuts.html) 将应用通过门户或 xx-hotkey-v1 注册热键的支持标为 26.12 起。后续可按实际桌面能力接入原生注册，并保留用户对授权的控制。

当前后端利用 [niri 的文件引用与热重载](https://niri-wm.github.io/niri/Configuration%3A-Include.html)。仅在设置页获得焦点且用户明确开始录入时临时请求快捷键抑制。录入成功、取消、超时或失焦会释放请求。应用不需要读取输入设备，也不需要登录自启动。

1. **编辑草稿**　解析 KDL 节点和递归引用，忽略注释和禁用项。检查内部重复和外部冲突，提供推荐和 F1 / F3 两套方案。允许只设置个别动作。
2. **确认与验证**　确认页列出键位、目标路径和退出后的行为。确认按钮与上一步错开，避免双击误触。后台任务检查目录锁、文件归属及当前内容，在同目录创建临时文件，用 `niri validate` 验证组合后的配置。写入前再次检查。
3. **启用和移除**　首次备份主配置，在开头引用单独的快捷键文件，保留用户后续绑定的优先级。更新时原子替换托管文件，移除时只删可验证的引用及托管文件。备份不参与自动恢复，避免覆盖启用后其他配置改动。多文件变更之间若发生中断，下一次检测对不匹配的文件会停止操作，交由用户检查。
4. **升级兼容**　当旧进程无法识别 `shortcuts` 命令时，新版独立显示设置面板，关闭后退出，已存在的会话与未保存图片继续保留。

## 3. 数据路径与风险

1. **会话与命令**　用当前 Wayland 会话内的本地套接字转发唤起、截图、粘贴、恢复、退出等命令。只接收约定动作，限制请求大小，处理重复启动和意外退出留下的地址。无网络服务。阻塞的图片编解码、文件和剪贴板工作移出 UI 事件循环。
2. **采集与坐标**　先收起面板和自身浮层，等合成器接收提交，再获取所有输出。所有帧完成才打开选区，超时、拒绝、输出变动时释放输入。处理行跨度、通道顺序、翻转、旋转。用统一的逻辑坐标表示矩形，物理像素用半开区间。单屏直接裁原始像素，跨屏用相交屏幕中最大的像素密度投影公共边界，取整一次，空白位置保留透明。用合成棋盘和非对称色块测试接缝、负坐标、反向拖动、边角。
3. **标注**　文档保留底图和标注操作，撤销只移动历史位置，新笔画截断重做分支。预览与导出共用像素坐标和样式。马赛克可以弱化细节，敏感内容应使用纯色实心遮挡。复制与 PNG 输出均只含合成结果，绝不包含操作条、选框或撤销栈。
4. **钉图**　每张图独立维护位置、显示比例、透明度、穿透和可见性。视图透明度不破坏原始像素。隐藏可恢复，移除与清空历史有独立操作。最后一块显示器拔出或布局改变时清理失效交互，保证能找回钉图。
5. **隐私与资源**　只在明确操作后抓屏或读剪贴板。默认历史仅限当前进程、限制容量。仅用户主动保存的图片写入目标目录。保存用独占创建避免覆盖，失败保留可重试内容。不要记录像素、剪贴板明文或窗口标题。空闲等待事件，避免常时重绘。对超大文件设限。

## 4. 开发顺序与通过条件

| 阶段 | 产出 | 进入下一阶段的检查 |
| --- | --- | --- |
| M0 环境与方案 | 本文、能力清单、隔离测试会话 | 核对本机协议、字体、工具链。真实用户桌面只做无像素探测 |
| M1 平台与模型 | Rust 项目、单实例、Wayland 输出和输入、EGL、帧采集、像素模型 | 能在隔离合成器中显示中文 egui 面板，正确退出。能从已知测试画面取回正确像素 |
| M2 截图闭环 | 框选、放大镜、键鼠微调、工具栏、标注、复制与保存 | 反向拖动、不同缩放、取消、空选区、贴边、撤销和像素精确性有实测。复制和导出的 PNG 不出现 UI |
| M3 钉图闭环 | 多图、剪贴板、历史、编辑、显示变换、穿透恢复 | 可以跨应用对照，点击图外仍能操作下层。复制后可再次贴图，重复命令不出现第二个实例 |
| M4 交付 | 可执行文件、安装和快捷键示例、中文使用说明、测试结果 | fmt、clippy、测试、release 构建、KDL 校验。用独立 Wayland 会话做鼠标键盘端到端操作，检查截图、透明区域、剪贴板以及隐藏恢复，列出未验证项 |
| M5 后续 | Windows 与其他 Linux 桌面、会话持久化等 | 逐个后端跑同一像素样例和交互用例，实际测试后再声明平台兼容性 |

验收优先级是图片与剪贴板内容正确、随时可取消和恢复、快捷操作顺畅，然后才是额外工具。性能数据只报告已测环境。隔离会话的通过结果与用户三屏物理机的实际验证分开记录。

## 5. 首版结果与下一步

M0 至 M4 已落实到代码、项目内 Linux 成品、可选安装脚本和[验证记录](TESTING.md)。首版把托盘、文件选择和中文输入提前纳入范围。窗口检测只处理 niri 提供的可见几何信息。选区中的标注可撤销与重做，完成钉图或应用修改后会合成新图。设置可持久化，钉图及历史仍只存在当前进程。全局绑定保持用户可选。

0.3.0 将深浅外观统一到黑白银色阶。主操作使用预先渲染的银色取景框和图钉，其余操作使用单色线条图标。控制台和托盘共用同一标志。工具选择采用明暗反转，错误和危险操作保留红色提示。只有界面使用主题色，截图、色卡和标注像素沿用原有处理路径。首页从已启用的配置中读取截图和钉图快捷键。

后续按平台分别验收，优先推进 Windows。

1. **分离宿主接口**　当前 `desktop`、`editor`、`markup`、`pins` 管理几何、操作历史和图片，`ui` 只生成 egui 绘制及操作区域。迁移前将 Unix 套接字、字体发现、保存目录打开方式和 Linux 宿主分别隔离。为新宿主定义输出枚举、帧采集、浮层定位与输入区域、剪贴板、热键、单实例转发接口。保留离屏图像测试作为跨平台基准。
2. **Windows 采集与置顶**　在 Windows 机器上原型验证 [Windows.Graphics.Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) 的显示器采集、授权和边框行为。使用 [Per-Monitor DPI](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows) 处理混合缩放，测试负原点和动态 DPI 变更。用 [SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) 验证钉图层级与焦点，用 [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) 实现可取消的快捷键注册，报告冲突。平台特性需包含穿透恢复、原生文字输入和透明 PNG 剪贴板互操作。
3. **其他桌面**　优先验证可复用现有协议的 Wayland 合成器，再单独试验 GNOME 和 KDE 的截图门户、授权流程与窗口置顶能力。能力缺失时显示明确提示。每个桌面需实测快捷唤起、截图、无损导出、钉图置顶与穿透恢复。
4. **功能扩展**　先增加标注对象选中与移动、可选自动对齐、可选会话恢复。历史落盘需独立开关、保留时长和彻底清除入口。OCR、滚动拼接和 HDR 应各自用独立样例验证识别率、接缝及色彩，不与平台移植绑在一起。
