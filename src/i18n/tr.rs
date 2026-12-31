//! Typed, paired translations. Each language must use every named argument.
//! Call sites pass values, never strings to be searched or translated.
use super::Locale;
use std::fmt::Display;

macro_rules! messages {
    ($($name:ident $(($($arg:ident),+))? => $en:literal, $zh:literal;)+) => {
        $(messages!(@entry $name $(($($arg),+))? => $en, $zh);)+
    };
    (@entry $name:ident => $en:literal, $zh:literal) => {
        pub fn $name() -> &'static str {
            match Locale::current() {
                Locale::En => $en,
                Locale::Zh => $zh,
            }
        }
    };
    (@entry $name:ident ($($arg:ident),+) => $en:literal, $zh:literal) => {
        pub fn $name($($arg: impl Display),+) -> String {
            match Locale::current() {
                Locale::En => format!($en, $($arg = $arg),+),
                Locale::Zh => format!($zh, $($arg = $arg),+),
            }
        }
    };
}

messages! {
    language => "Language", "语言";
    follow_system => "Follow system", "跟随系统";
    missing_font => "Install fontconfig and a CJK font such as Noto Sans CJK.", "请安装 fontconfig 和中文字体，例如 Noto Sans CJK。";
}

// Control panel
messages! {
    back => "Back", "返回";
    pins => "Pins", "钉图管理";
    recent => "Recent captures", "最近截图";
    shortcuts => "Keyboard shortcuts", "快捷键";
    preferences => "Preferences", "偏好设置";
    global_shortcuts => "Global shortcuts", "全局快捷键";
    dark_theme => "Dark theme", "深色外观";
    light_theme => "Light theme", "浅色外观";
    dismiss_console => "Close panel  Esc", "收起控制台  Esc";
    show_all => "Show all", "显示全部";
    hide_all => "Hide all", "隐藏全部";
    open_image => "Open image", "打开图片";
    save_folder => "Save folder", "保存目录";
    quit => "Quit SnapPin", "退出 SnapPin";
    view_all => "View all", "查看全部";
    empty_recent => "No captures yet", "暂无截图";
    recent_hint => "Copy, save or pin a capture to see it here.", "复制、保存或钉住后，截图会显示在这里";
    history_paused => "History paused", "已暂停记录";
    enable_history => "Turn on capture history in Preferences.", "可在偏好设置中开启本次会话的截图历史";
    click_to_pin => "Click to pin", "点击钉住";
    capture => "Capture", "截取屏幕";
    capture_hint => "Select, mark up, pick colors", "框选、标注与取色";
    pin_clipboard => "Pin clipboard", "剪贴板钉图";
    clipboard_hint => "Images, text and colors", "图片、文字与色值";
    global_and_local(key,local) => "Global  {key}  ·  In panel  {local}", "全局  {key}  ·  控制台内  {local}";
    magnifier => "Magnifier", "放大镜";
    magnifier_hint => "Show a pixel grid, coordinates and color values", "框选时显示像素网格、坐标和色值";
    detect_windows => "Detect windows", "识别窗口";
    detect_hint => "Click a window to capture its visible area", "单击截取窗口所在的可见区域";
    pointer => "Show pointer", "包含指针";
    pointer_hint => "Include the mouse pointer in captures", "将截图时的系统指针保留在图像中";
    history => "History", "截图历史";
    history_hint => "This session only. Turning this off clears history.", "仅保留本次会话，关闭会清空历史";
    theme_hint => "Use a light panel, toolbar and menus", "同步切换控制台、工具栏与菜单";
    autostart => "Start at login", "开机自启动";
    autostart_hint => "Run in the background when you sign in", "登录后在后台运行，不弹出控制台";
    login_retry => "Unavailable. Click to check again.", "暂时不可用，点击重新检测";
    login_check_failed(reason) => "Cannot check the login item. {reason}", "无法检查启动项。{reason}";
    login_change_failed(reason) => "Cannot update the login item. {reason}", "无法更改启动项。{reason}";
    login_changed => "The login item changed elsewhere. Check it and try again.", "启动项已在别处更改，请核对后重试";
    change_folder => "Change", "更改目录";
    reset_folder => "Restore the default save folder", "恢复默认保存目录";
    capture_section => "Capture", "截图";
    capture_or_pin => "Capture / pin here", "控制台截图 / 钉图";
    select_screen => "Select one screen", "选择单屏";
    nudge => "Move selection", "微调选区";
    arrows => "Arrow keys", "方向键";
    resize => "Resize selection", "调节右下边界";
    shift_arrows => "Shift + Arrows", "Shift + 方向键";
    copy_color => "Copy color", "复制色值";
    copy_or_pin => "Copy / pin", "复制 / 钉住";
    save_png => "Save PNG", "保存 PNG";
    undo_redo => "Undo / redo", "撤销 / 重做";
    pin_section => "Pins", "钉图";
    move_zoom => "Move / zoom", "移动 / 缩放";
    drag_scroll => "Drag / scroll", "拖动 / 滚轮";
    opacity => "Opacity", "透明度";
    ctrl_scroll => "Ctrl + scroll", "Ctrl + 滚轮";
    resume_edit => "Annotate", "继续标注";
    space => "Space", "空格";
    rotate_flip => "Rotate / flip", "旋转 / 翻转";
    transform_keys => "1, 2 / 3, 4", "1、2 / 3、4";
    reset_size => "Actual size", "原始大小";
    collapse => "Thumbnail", "收为缩略图";
    shift_double_click => "Shift + double-click", "Shift + 双击";
    hide_temporarily => "Hide", "临时隐藏";
    double_click => "Double-click", "双击";
    click_through => "Click-through", "鼠标穿透";
    no_pins => "No pins yet", "还没有钉图";
    no_history => "No captures yet", "还没有截图记录";
    pin_hint => "Press Ctrl + T after capturing, or pin from the clipboard.", "截图后按 Ctrl + T，或直接钉住剪贴板内容。";
    session_hint => "Your captures stay here for this session.", "已完成的截图会保存在本次会话中。";
    hidden => "Hidden", "已隐藏";
    visible => "Visible", "已显示";
    pin_summary(status,percent) => "{status}   ·   {percent:.0}% opacity", "{status}   ·   不透明度 {percent:.0}%";
    locate => "Bring into view", "找回并显示";
    disable_pass => "Turn off click-through", "解除穿透";
    toggle => "Show / hide", "显示 / 隐藏";
    copy => "Copy", "复制";
    remove_pin => "Remove pin", "移除钉图";
    pin => "Pin", "钉住";
    save => "Save", "保存";
    remove_recent => "Remove from history", "从历史移除";
    restore_all => "Restore all", "全部找回";
    confirm_clear => "Click again to clear", "再次点击确认清空";
    clear_history => "Clear history", "清空截图历史";
    previous_page => "Previous page", "上一页";
    next_page => "Next page", "下一页";
}

#[cfg(not(target_os = "macos"))]
messages! {
    login_other => "Another copy is linked. Turn off to unlink it.", "已关联其他路径，关闭后可重新启用";
    login_path => "Move SnapPin to a supported path and reopen it.", "请将 SnapPin 移到支持的路径后重新打开";
    login_conflict => "The existing SnapPin startup entry has custom settings. It was left intact.", "已有同名启动项或内容已修改，已保留原设置";
}

#[cfg(target_os = "macos")]
messages! {
    login_approval => "Allow in System Settings → Login Items", "请在系统设置的登录项中允许 SnapPin";
    login_bundle => "Open SnapPin.app from Applications to manage login items.", "请从「应用程序」打开 SnapPin.app 来管理登录项";
}

#[cfg(windows)]
messages! {
    login_approval => "Allow in Settings → Apps → Startup", "请在系统设置的「应用 → 启动」中允许 SnapPin";
}

#[cfg(any(windows, target_os = "macos"))]
messages! {
    login_remove => "Remove the login item", "移除登录项";
}

// Shortcut editor
messages! {
    shortcuts_hint => "Capture and pin from any app", "设置截图、钉图等桌面按键";
    checking => "Checking", "检测中";
    enabled => "Enabled", "已启用";
    unavailable => "Unavailable", "不可用";
    disabled => "Disabled", "未启用";
    reading_settings => "Reading settings…", "正在读取配置";
    refresh => "Refresh", "重新检测";
    conflict => "Conflict", "冲突";
    press_keys => "Press keys…", "请按下组合键…";
    record => "Click to record", "点击录入";
    unassigned => "Unassigned", "未设置";
    clear_binding => "Clear this shortcut", "清除这项绑定";
    checking_keys => "Checking shortcuts…", "正在检查快捷键设置…";
    record_hint => "Esc cancels, Backspace clears. Recording stops after 15 seconds.", "按 Esc 取消，退格清除。15 秒后自动结束录入。";
    path_changed => "The launch path changed. Review and apply the new path.", "启动路径已改变，请检查并应用新路径。";
    set_or_disable => "Set a shortcut or choose Disable to remove existing bindings.", "请设置一个快捷键，或点“停用”移除已启用的绑定。";
    changes_pending => "Review and apply your changes to use the new shortcuts.", "更改尚未生效，请检查后应用。";
    key_hint => "Click a key to record a shortcut. Global shortcuts take priority over app shortcuts.", "点击右侧键位录入组合键。全局按键会优先于应用内快捷键。";
    recommended => "Suggested", "推荐键位";
    classic => "F1 / F3", "F1 / F3 方案";
    disable => "Disable", "停用";
    review_changes => "Review changes", "检查更改";
    review_enable => "Review & enable", "检查并启用";
    confirm_enable_title => "Enable global shortcuts?", "确认启用全局快捷键";
    confirm_enable => "Enable", "确认启用";
    niri_enable_hint => "SnapPin will back up your niri config and add an optional include at the top.", "首次启用会备份主配置，并在开头添加一行可选引用。";
    confirm_update_title => "Update global shortcuts?", "确认更新全局快捷键";
    apply_changes => "Apply changes", "应用更改";
    niri_update_hint => "SnapPin will update its shortcut file and leave your other niri settings alone.", "只更新 SnapPin 的快捷键文件，其他 niri 配置保持不变。";
    confirm_disable_title => "Disable global shortcuts?", "确认停用全局快捷键";
    confirm_disable => "Disable", "确认停用";
    niri_disable_hint => "SnapPin will remove its include and shortcut file and keep the original backup.", "移除 SnapPin 的引用和快捷键文件，保留原配置备份。";
}

// Desktop registration
#[cfg(any(windows, target_os = "macos"))]
messages! {
    register_hint => "Other apps may lose access to these keys when SnapPin registers them.", "向系统注册以下组合键。其他程序可能无法继续使用相同按键。";
    update_hint => "If any new shortcut is unavailable, SnapPin will keep your current shortcuts.", "先检查新键位，注册失败时保留原有快捷键。";
    unregister_hint => "Release these keys now and leave them unassigned on future launches.", "立即释放以下按键，下次启动时也不会再注册。";
}

// niri settings
#[cfg(target_os = "linux")]
messages! {
    main_config => "Main config", "主配置";
}

// Shortcut file
messages! {
    key_file => "Shortcuts", "按键文件";
}

// niri launcher
#[cfg(target_os = "linux")]
messages! {
    launcher => "Launcher", "启动程序";
}

// Desktop app
#[cfg(any(windows, target_os = "macos"))]
messages! {
    current_app => "App", "当前程序";
}

// Shortcut help
messages! {
    disabled_hint => "Shortcuts in the panel will still work.", "停用后仍可使用控制台内的快捷键。";
    niri_reload_hint => "niri will reload automatically. These keys can also launch SnapPin after you quit.", "niri 将自动重载。退出 SnapPin 后这些按键仍会启动程序。";
    runtime_hint => "Shortcuts work while SnapPin is running and return when you reopen it.", "快捷键仅在 SnapPin 运行时生效，下次打开时自动恢复。";
    revise => "Go back", "返回修改";
    validating => "Checking…", "正在校验…";
}

// Capture and pins
messages! {
    enter_text => "Type here…", "输入文字…";
    select_hint => "Drag to select  ·  Click a window  ·  C for color  ·  Esc to cancel", "拖动框选  ·  单击选窗口  ·  C 取色  ·  Esc 取消";
    select_full_hint => "Drag to select  ·  Ctrl + A for screen  ·  C for color  ·  Esc to cancel", "拖动框选  ·  Ctrl + A 全屏  ·  C 取色  ·  Esc 取消";
    palette => "Color and stroke  Tab", "颜色与线宽  Tab";
    undo => "Undo  Ctrl + Z", "撤销  Ctrl + Z";
    redo => "Redo  Ctrl + Y", "重做  Ctrl + Y";
    cancel => "Cancel  Esc", "取消  Esc";
    save_png_key => "Save PNG  Ctrl + S", "保存 PNG  Ctrl + S";
    apply => "Apply", "应用";
    apply_key => "Apply to pin  Enter", "应用到钉图  Enter";
    pin_key => "Pin to screen  Ctrl + T", "钉在屏幕  Ctrl + T";
    copy_key => "Copy  Ctrl + C", "复制  Ctrl + C";
    width_hint(w) => "Width {w} · Scroll to adjust", "粗细 {w} · 滚轮微调";
    edit_key => "Annotate  Space", "标注  Space";
    save_key => "Save  Ctrl + S", "保存  Ctrl + S";
    menu_key => "More options  Right-click", "更多操作  右键";
    hide_key => "Hide  Double-click", "隐藏  双击";
    remove_key => "Remove pin  Delete", "移除钉图  Delete";
    rotate_left => "Rotate left  1", "逆时针  1";
    rotate_right => "Rotate right  2", "顺时针  2";
    flip_horizontal => "Flip horizontally  3", "水平翻转  3";
    flip_vertical => "Flip vertically  4", "垂直翻转  4";
    pin_opacity => "Opacity", "不透明度";
    decrease => "Decrease", "降低";
    increase => "Increase", "提高";
    annotate => "Annotate", "标注";
    expand => "Expand", "展开";
    thumbnail => "Thumbnail", "缩略图";
    hide => "Hide", "隐藏";
    tool_select => "Select / move  V", "选择 / 移动  V";
    tool_rect => "Rectangle  R", "矩形  R";
    tool_oval => "Ellipse  O", "椭圆  O";
    tool_line => "Line  L", "直线  L";
    tool_arrow => "Arrow  A", "箭头  A";
    tool_pen => "Pen  P", "画笔  P";
    tool_highlight => "Highlighter  H", "荧光笔  H";
    tool_text => "Text  T", "文字  T";
    tool_number => "Number  N", "序号  N";
    tool_mosaic => "Pixelate  M", "马赛克  M";
    tool_blur => "Blur  B", "模糊  B";
    tool_cover => "Redact  D", "实心遮挡  D";
    tool_erase => "Erase annotations  E", "擦除标注  E";
}

// Session
messages! {
    settings_fallback => "Could not read preferences. Using defaults.", "无法读取设置，已使用默认值";
    finish_markup => "Finish editing before setting up shortcuts.", "请先完成当前标注，再设置快捷键";
    finish_capture => "Finish or cancel the current capture first.", "请先完成或取消当前截图";
    restored(count) => "Pins restored · {count}", "已找回 {count} 张钉图";
    pass_disabled => "Click-through is off.", "已解除鼠标穿透";
    busy => "SnapPin is busy. Try again in a moment.", "任务繁忙，请稍后重试";
    copied => "Copied to clipboard", "已复制到剪贴板";
    saved(path) => "Saved to {path}", "已保存到 {path}";
    local_dir => "Choose a local folder.", "请选择本地文件夹";
    pin_limit => "Remove some pins to make room for more.", "钉图已达数量或容量上限，请先移除部分钉图";
    picker_busy => "Finish choosing a file or folder first.", "已有文件选择窗口，请先完成选择";
    open_folder_failed => "Could not open the save folder.", "无法打开保存目录";
    pass_enabled => "Click-through is on. Turn it off in the panel.", "已穿透 · 可在控制台解除";
    select_first => "Select an area first.", "请先选择截图范围";
}

// Global shortcuts
messages! {
    restore_pins => "Restore all pins", "找回全部钉图";
    open_panel => "Open panel", "打开控制台";
    unlock_pins => "Disable click-through", "解除鼠标穿透";
    bad_modifier => "Unsupported modifier key", "不支持的修饰键";
    bad_key => "Use a letter, number, function key or a key such as Print.", "请使用字母、数字、功能键或 Print 等常用键";
    key_needs_modifier => "Add Ctrl, Alt or Super to avoid interfering with typing.", "普通键请搭配 Ctrl、Alt 或 Super，避免影响日常输入";
    duplicate_key(label) => "Also assigned to “{label}”", "与“{label}”重复";
    key_taken(file) => "In use by {file}", "已被 {file} 占用";
    need_key => "Set at least one shortcut.", "请至少选择一个快捷键";
    record_timeout => "Recording timed out. Shortcut unchanged.", "录入超时，原键位未变";
    niri_enabled => "Enabled · niri will reload shortcuts automatically.", "已启用 · niri 将自动重载快捷键";
    niri_updated => "Updated · niri will reload shortcuts automatically.", "已更新 · niri 将自动重载快捷键";
    native_enabled => "Enabled while SnapPin is running.", "已启用 · SnapPin 运行时生效";
    native_updated => "Updated · New shortcuts are active.", "已更新 · 新快捷键已生效";
    shortcuts_disabled => "Global shortcuts removed.", "已停用 · 已移除 SnapPin 的全局绑定";
}

// Files, images and clipboard
messages! {
    no_config_dir => "Could not locate the preferences folder.", "无法确定设置目录";
    open_failed => "Could not open the image.", "无法打开图片";
    choose_small_image => "Choose a local image up to 128 MiB.", "请选择 128 MiB 以内的本地图片";
    image_too_large => "Image data exceeds 128 MiB.", "图片数据超过 128 MiB";
    unknown_image => "Unrecognized image format.", "无法识别图片格式";
    decode_failed => "Could not decode the image.", "图片解码失败";
    create_dir_failed => "Could not create the capture folder.", "无法创建截图目录";
    create_file_failed => "Could not create the capture file.", "无法创建截图文件";
    encode_failed => "Could not encode the PNG.", "无法编码 PNG";
    incomplete_write => "Could not write the entire capture.", "无法完整写入截图";
    save_failed => "Could not save the capture.", "无法保存截图";
    name_collision => "That file name is taken. Try again.", "截图文件名冲突，请重试";
    empty_image => "Empty image dimensions", "图像尺寸为空";
    too_large(w,h) => "Image too large ({w} × {h})", "图像过大（{w} × {h}）";
    off_screen => "Select an area on screen.", "请在屏幕范围内选择区域";
    empty_clipboard => "No usable content on the clipboard.", "剪贴板中没有可显示的内容";
    text_limit => "Select up to 8,192 characters.", "文字过长，请选择 8192 个字符以内的内容";
    too_many_lines => "Too many lines. Pin the text in smaller sections.", "文字行数过多，请分段钉图";
    note_failed => "Could not render the text.", "无法创建文字图像";
}

// Command line
messages! {
    too_many_args => "Too many arguments. Run snappin --help.", "参数过多，请运行 snappin --help";
    need_image_path => "Specify an image path.", "请指定图片路径";
    not_file => "The file does not exist or is not a regular file.", "文件不存在或不是普通文件";
    unknown_command(action) => "Unknown command “{action}”. Run snappin --help.", "无法识别的命令 {action}，请运行 snappin --help";
}

// Wayland session
#[cfg(target_os = "linux")]
messages! {
    no_runtime => "XDG_RUNTIME_DIR is missing. Run SnapPin in a Wayland session.", "找不到 XDG_RUNTIME_DIR，请在 Wayland 会话中运行";
    no_display => "WAYLAND_DISPLAY is missing. Run SnapPin in a Wayland session.", "找不到 WAYLAND_DISPLAY，请在 Wayland 会话中运行";
}

// Local control
#[cfg(unix)]
messages! {
    unsafe_session => "The session directory must be private to the current user.", "会话目录应由当前用户独占";
    command_failed => "Could not send the command.", "命令发送失败";
    session_failed => "SnapPin is running but its session is unreachable.", "SnapPin 已启动但无法连接该会话";
}

// Tray and transfers
messages! {
    toggle_pins => "Show or hide pins", "显示 / 隐藏钉图";
    copy_image_failed => "Could not copy the image.", "无法复制图片";
    copy_text_failed => "Could not copy the text.", "无法复制文字";
    copy_first => "Copy an image, text or a color first.", "请先复制图片、文字或色值";
}

// Wayland clipboard
#[cfg(target_os = "linux")]
messages! {
    no_clipboard => "The clipboard is empty or unavailable.", "无法读取剪贴板或剪贴板为空";
    paste_timeout => "Timed out reading the clipboard.", "读取剪贴板超时";
    paste_too_large => "Clipboard content is too large.", "剪贴板内容过大";
    paste_encoding => "Clipboard text is not UTF-8.", "剪贴板文字不是 UTF-8";
}

// File pickers
messages! {
    choose_image => "Choose an image to pin", "选择要钉住的图片";
    images => "Images", "图片";
    choose_dir => "Choose a folder for SnapPin captures", "选择 SnapPin 截图保存目录";
}

// Wayland diagnostics
#[cfg(target_os = "linux")]
messages! {
    niri_config(path) => "niri config  {path}", "niri 配置  {path}";
    keys_status(status) => "SnapPin global shortcuts  {status}", "SnapPin 全局快捷键  {status}";
    launch_path(path) => "Launcher  {path}", "启动程序  {path}";
    suggested => "Suggested", "推荐";
    no_conflict => "No configuration conflicts detected", "没有发现配置冲突";
    no_external_conflict => "No external conflicts detected", "未发现外部配置冲突";
    check_done => "Read-only check complete.", "只读检查结束。";
    wayland_failed => "Could not connect to Wayland.", "无法连接 Wayland";
    outputs(outputs) => "Displays  {outputs}", "输出数量  {outputs}";
    missing(name) => "  {name:<34} Missing", "  {name:<34} 缺失";
    optional(name) => "  {name:<34} Unavailable (optional)", "  {name:<34} 不可用（可选）";
    clipboard_unavailable => "  Clipboard unavailable. Use Save PNG and Open image.", "  剪贴板不可用，请使用保存 PNG 和打开图片。";
    compositor_missing => "Required display or compositor protocols are missing.", "当前合成器缺少必要的协议或输出";
    font_ready => "  Chinese UI font                    Available", "  中文字体                           可用";
    font_missing => "  Chinese UI font                    Missing. Install fontconfig and a CJK font.", "  中文字体                           未找到，请安装 fontconfig 和中文字体";
    egl_ready(size) => "  EGL / OpenGL ES 3                  Available, max texture size {size}", "  EGL / OpenGL ES 3                  可用，最大纹理边长 {size}";
    doctor_done => "Check complete. Screen and clipboard contents were left unread.", "检查结束，未读取屏幕或剪贴板内容。";
}

// Wayland capture and input
#[cfg(target_os = "linux")]
messages! {
    wayland_unavailable => "Could not connect to the Wayland desktop.", "无法连接 Wayland 桌面";
    layer_shell_missing => "This desktop lacks Layer Shell. Use niri or another compatible compositor.", "桌面不支持 Layer Shell，请使用 niri 等兼容环境";
    viewporter_missing => "wp_viewporter is unavailable.", "缺少 wp_viewporter";
    no_screens => "No displays available.", "找不到可用的屏幕";
    wayland_events(e) => "Could not listen for Wayland events · {e}", "无法监听 Wayland 事件 {e}";
    control_events(e) => "Could not listen for commands · {e}", "无法监听控制命令 {e}";
    worker_events(e) => "Could not listen for background tasks · {e}", "无法监听后台任务 {e}";
    picker_events(e) => "Could not listen for the file picker · {e}", "无法监听文件选择窗口 {e}";
    egl_failed => "Could not initialize Wayland EGL.", "无法初始化 Wayland EGL";
    no_gl_alpha => "No OpenGL ES 3 configuration with an alpha channel.", "找不到带透明通道的 OpenGL ES 3 配置";
    egl_surfaceless => "The EGL driver lacks support for surfaceless contexts.", "EGL 驱动不支持无窗口的渲染上下文";
    egui_failed(err) => "Could not initialize egui · {err}", "egui 初始化失败 {err}";
    keyboard_failed(err) => "Could not initialize the keyboard · {err}", "键盘初始化失败 {err}";
    pointer_failed(err) => "Could not initialize the pointer · {err}", "指针初始化失败 {err}";
    no_screencopy => "Screen capture needs wlr-screencopy on this desktop.", "当前桌面未提供 wlr-screencopy，无法冻结屏幕";
    no_outputs => "No displays available.", "没有可用的屏幕";
    capture_timeout => "Timed out waiting for the screen. Try again.", "等待屏幕画面超时，请重试";
    unknown_buffer => "Unknown screen buffer format.", "无法识别屏幕缓冲区格式";
    missing_memory => "Did not receive shared memory.", "未收到共享内存";
    missing_format => "Missing display format.", "缺少屏幕格式";
    capture_denied => "The compositor denied or cancelled the capture.", "合成器拒绝或中止了截图";
    shared_memory_unsupported => "This display cannot capture to shared memory.", "屏幕不支持共享内存截图";
    bad_buffer_size => "Invalid screen buffer dimensions.", "屏幕缓冲区尺寸异常";
    duplicate_buffer => "Duplicate screen buffer.", "重复的屏幕缓冲区";
    pixel_format(other) => "Unsupported screen pixel format {other}", "暂不支持屏幕像素格式 {other}";
    incomplete_buffer => "Incomplete screen buffer data.", "屏幕缓冲区数据不完整";
}

// niri configuration
#[cfg(target_os = "linux")]
messages! {
    niri_required => "Start a niri session to configure shortcuts. No changes made.", "需要运行中的 niri 会话，当前不会修改桌面";
    niri_no_dir => "Could not locate the niri config folder.", "找不到 niri 配置目录";
    config_changed => "The config path changed. Refresh and try again.", "配置路径已改变，请重新检测";
    path_encoding => "The app path must be UTF-8.", "程序路径需要使用 UTF-8";
    bad_path => "This app path cannot be used for a shortcut.", "程序路径不适合作为快捷键目标";
    bad_shortcut_file => "Could not parse the shortcut file.", "快捷键文件无法解析";
    missing_shortcut => "Missing shortcut", "缺少快捷键";
    invalid_action => "Invalid action", "操作无效";
    invalid_command => "Invalid command", "命令无效";
    missing_executable => "Missing shortcut executable", "缺少快捷键程序路径";
    modified_shortcuts => "The shortcut file was edited manually.", "快捷键文件已被手动编辑";
    read_config(file) => "Could not read the config file {file}.", "无法读取配置文件 {file}";
    open_file(file) => "Could not open {file}.", "无法打开 {file}";
    config_encoding => "Could not read the config as UTF-8.", "无法读取 UTF-8 配置";
    config_too_large => "The configuration file is too large.", "配置文件过大";
    config_missing(file) => "Could not find {file}. Check NIRI_CONFIG.", "找不到 {file}，请检查 NIRI_CONFIG";
    unsafe_file(file) => "Refused to write {file}. It must be a regular, unlinked file owned by you.", "{file} 不是当前用户的独立普通文件，已停止写入";
    includes_limit => "Too many or excessively large included niri files.", "niri 引用文件过多或过大";
    parse_config(file) => "Could not parse {file}. Check your niri configuration.", "无法解析 {file}，请先检查 niri 配置";
    bad_include => "Unrecognized niri include path.", "无法识别 niri 的 include 路径";
    no_home => "Could not locate the home folder.", "无法确定主目录";
    bad_config_dir => "Invalid configuration folder.", "配置目录无效";
    unmanaged_include => "Found an unmanaged snappin-hotkeys.kdl include. Files unchanged.", "发现未托管的 snappin-hotkeys.kdl 引用，未修改文件";
    bad_niri_config => "Could not parse the main niri configuration.", "无法解析 niri 主配置";
    duplicate_include => "Found multiple SnapPin includes. Check your configuration.", "发现多处 SnapPin 引用，请检查配置";
    same_path => "The main config, shortcut file and backup need different names.", "主配置不能与快捷键文件或备份重名";
    mismatch => "The SnapPin include and shortcut file do not match. Files unchanged.", "SnapPin 引用与快捷键文件不匹配，已保留原文件";
    external_changes => "The shortcut file was changed externally. File preserved.", "快捷键文件已被外部修改，已保留原文件";
    temp_failed => "Could not create a temporary file in the niri folder.", "无法在 niri 目录创建临时文件";
    write_config => "Could not write the configuration.", "无法写入配置";
    no_niri => "Could not find niri to validate the configuration.", "找不到 niri，无法校验配置";
    validation_failed => "No changes applied. Run niri validate to check the configuration.", "niri 配置校验失败，未应用更改。请先运行 niri validate";
    validation_timeout => "niri validation timed out. No changes applied.", "niri 校验超时，未应用更改";
    stale_config => "The file changed after validation. Refresh and try again.", "文件在校验后已改变，请重新检测";
    atomic_failed => "Could not replace the configuration file atomically.", "无法原子替换配置文件";
    locked => "Another app is updating niri shortcuts.", "有其他程序正在更新 niri 快捷键";
    changed_elsewhere => "Shortcuts changed elsewhere. Reopen Preferences.", "快捷键已在别处改变，请重新打开设置";
    executable_moved => "The app has moved. Restart SnapPin.", "程序位置已改变，请重启 SnapPin";
    changed_during_check => "The configuration changed during validation. Refresh and try again.", "配置在校验期间发生变化，请重新检测";
    backup_failed => "Could not back up the original configuration.", "无法保存原配置备份";
    create_shortcuts => "Could not create the SnapPin shortcuts file.", "无法创建 SnapPin 快捷键文件";
    delete_failed => "Shortcuts disabled. Could not delete the old file.", "快捷键已停用，旧文件无法删除";
    keep_edited => "Shortcuts disabled. The externally edited file was preserved.", "快捷键已停用，已保留外部修改的快捷键文件";
    already_disabled => "No global shortcuts are enabled.", "没有已启用的全局快捷键";
}

// Windows and macOS
#[cfg(any(windows, target_os = "macos"))]
messages! {
    open_clipboard => "Could not open the clipboard.", "无法打开剪贴板";
    bad_clipboard_image => "Invalid clipboard image.", "剪贴板图片数据无效";
    clipboard_text_limit => "Clipboard text is too long.", "剪贴板文字过长";
    exiting => "SnapPin is closing.", "程序正在退出";
    app_config(path) => "App configuration  {path}", "应用配置  {path}";
    no_monitors => "No displays found.", "找不到显示器";
    tray_failed(e) => "SnapPin · Tray unavailable · {e:#}", "SnapPin · 托盘不可用 {e:#}";
    registration_failed => "Some shortcuts are unavailable. Open Global shortcuts to check for conflicts.", "部分全局快捷键无法注册，请打开快捷键设置检查冲突。";
    no_hotkey_service => "The system shortcut service is unavailable.", "系统全局快捷键服务不可用";
    check_access => "Capture timed out. Check screen recording permission and your displays.", "截图超时，请检查屏幕录制权限或显示器状态";
    picker_failed => "Could not open the file picker.", "无法启动文件选择器";
    layout_changed => "The display layout changed. Capture again.", "显示器布局有变化，请重新截图";
    bad_key_file => "Invalid shortcut settings file.", "快捷键设置文件无效";
    corrupt_key_file => "Shortcut settings are damaged. Check hotkeys.json.", "快捷键设置文件损坏，请检查 hotkeys.json";
    unsupported_chord(key) => "This system does not support {key}.", "系统不支持 {key}";
    shortcuts_path(path) => "Shortcut settings  {path}", "快捷键设置  {path}";
    keys_off => "Global shortcuts are disabled.", "未启用全局快捷键";
    valid_key(key) => "{key}  Valid shortcut format", "{key}  格式有效";
    check_native_done => "Read-only check complete. SnapPin checks for conflicts when registering shortcuts.", "只读检查结束。系统占用情况在 SnapPin 注册按键时检查。";
    start_hotkeys => "Could not start the global shortcut service.", "无法启动全局快捷键服务";
    refresh_keys => "Another app changed these shortcuts. Refresh and try again.", "快捷键已被其他程序修改，请重新检测";
    register_failed(key) => "Could not register {key}. The key may be in use. Previous settings kept.", "无法注册 {key}，按键可能已被占用。原设置已保留。";
    system_or_app => "the system or another app", "系统或其他应用";
    save_keys_failed => "Could not save shortcuts. Previous settings kept.", "无法保存全局快捷键，原设置已保留";
}

// Windows IPC
#[cfg(windows)]
messages! {
    no_session => "Could not identify the desktop session.", "无法确定桌面会话";
    no_user_folder => "Could not locate the user folder.", "找不到用户目录";
    command_limit => "Command too long.", "命令过长";
    command_rejected => "SnapPin did not accept this command.", "SnapPin 未接受此命令";
    no_instance => "Could not connect to the running instance of SnapPin.", "无法连接正在运行的 SnapPin";
}

// Displays
#[cfg(any(windows, target_os = "macos"))]
messages! {
    disconnected => "No connected displays.", "找不到连接的显示器";
}

// Windows capture
#[cfg(windows)]
messages! {
    windows_info(count,scale) => "Windows · Win32 / GDI · Displays {count} · System scale {scale:.0}%", "Windows · Win32 / GDI · {count} 个显示器 · 系统缩放 {scale:.0}%";
    windows_ready => "Layered windows and desktop capture available. Screen and clipboard contents were left unread.", "分层窗口与桌面截图可用。未读取屏幕或剪贴板内容。";
    device_failed => "Could not create a graphics device context.", "无法创建图像设备";
    bitmap_size(w,h) => "Could not allocate a {w} × {h} bitmap.", "无法分配位图 {w} × {h}";
    init_bitmap => "Could not initialize the bitmap.", "无法初始化位图";
    read_desktop => "Could not read the current desktop.", "无法读取当前桌面";
    capture_display => "Could not capture the current display.", "无法捕获当前显示器";
    bad_pixels => "Invalid screen pixels.", "屏幕像素无效";
    bad_window => "Invalid window handle.", "无效的窗口句柄";
    transparent_failed => "Could not display the transparent window.", "无法显示透明窗口";
}

// macOS capture
#[cfg(target_os = "macos")]
messages! {
    mac_access => "Allow SnapPin in System Settings → Privacy & Security → Screen & System Audio Recording. Quit and reopen SnapPin, then try again.", "请在「系统设置 → 隐私与安全性 → 屏幕与系统音频录制」允许 SnapPin，退出并重新打开后再截图。";
    mac_info(width,height) => "macOS · ScreenCaptureKit · Main display {width} × {height} pt", "macOS · ScreenCaptureKit · 主屏 {width} × {height} pt";
    mac_ready => "Screen recording allowed. Screen and clipboard contents were left unread.", "已允许屏幕录制。未读取屏幕或剪贴板内容。";
    mac_no_access(hint) => "Screen recording permission required. {hint}", "尚未允许屏幕录制。{hint}";
    displays_timeout => "Timed out waiting for the display list.", "获取显示器列表超时";
    read_timeout => "Timed out reading a screen image.", "读取屏幕图像超时";
    lost_display => "A display disconnected. Capture again.", "显示器已断开，请重新截图";
    resolution_changed => "The display resolution changed. Capture again.", "屏幕分辨率发生变化，请重新截图";
    srgb_unavailable => "The sRGB color space is unavailable.", "sRGB 色彩空间不可用";
    capture_bitmap => "Could not create a capture bitmap.", "无法创建截图位图";
    layer_size => "Layer size mismatch.", "图层尺寸不匹配";
    layer_data => "Could not read the layer data.", "无法读取图层数据";
    layer_color => "Could not create the layer color space.", "无法创建图层色彩空间";
    layer_image => "Could not create the layer image.", "无法创建图层图像";
    appkit_window => "AppKit window unavailable.", "AppKit 窗口不可用";
    native_window => "Could not access the native window.", "无法获取原生窗口";
    native_layer => "Could not create the native layer.", "无法创建原生图层";
}

// niri also stores these six titles in its managed shortcut file. Its
// integrity check must be independent of the active display language.
pub fn shortcut_labels(locale: Locale) -> [&'static str; crate::shortcuts::COUNT] {
    match locale {
        Locale::En => [
            "Capture",
            "Pin clipboard",
            "Show / hide all",
            "Restore pins",
            "Open panel",
            "Click-through off",
        ],
        Locale::Zh => [
            "截取屏幕",
            "剪贴板钉图",
            "显示或隐藏全部",
            "找回全部钉图",
            "打开控制台",
            "解除鼠标穿透",
        ],
    }
}

pub fn help() -> &'static str {
    match Locale::current() {
        Locale::En => {
            "\
SnapPin · Capture and pin

Usage    snappin [command]

  hub             Open the control panel (default)
  shortcuts       Open global shortcut settings
  shortcuts-check [key]  Check shortcuts without changing them
  snip            Freeze the screen and start a capture
  paste           Pin an image, color or text from the clipboard
  pin <path>      Pin a local image
  toggle          Hide or show all pins
  restore         Bring hidden and off-screen pins back into view
  unlock          Turn off click-through for all pins
  daemon          Wait for commands in the background
  quit            Quit and clear session history
  doctor          Check the desktop and displays without capturing
  --version       Show the version

SnapPin stays open. Later commands go to the running instance on this desktop."
        }
        Locale::Zh => {
            "\
SnapPin · 截图与钉图

用法    snappin [命令]

  hub            打开控制台（默认）
  shortcuts      打开全局快捷键设置
  shortcuts-check [按键]  只读检查快捷键设置
  snip           冻结屏幕并开始截图
  paste          钉住剪贴板中的图片、颜色或文字
  pin <路径>     钉住已有的本地图片
  toggle         隐藏或显示全部钉图
  restore        找回隐藏或移出屏幕的钉图
  unlock         解除全部鼠标穿透
  daemon         只在后台等待命令
  quit           退出并清空内存历史
  doctor         只读检查运行环境与显示器
  --version      版本信息

首次启动后驻留，后续命令发给当前桌面的同一进程。"
        }
    }
}
