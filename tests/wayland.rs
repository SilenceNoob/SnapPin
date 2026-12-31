//! End-to-end tests start a private headless compositor. They do not connect
//! to the developer's Wayland socket, input devices or clipboard.
//! cargo test --test wayland -- --ignored --test-threads=1 --nocapture
#![cfg(target_os = "linux")]

use image::{Rgba, RgbaImage, imageops};
use std::{
    fs,
    io::Write,
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use wayland_client::{
    Connection, delegate_noop,
    globals::registry_queue_init,
    protocol::wl_pointer::{Axis, AxisSource, ButtonState},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as Manager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

const EXE: &str = env!("CARGO_BIN_EXE_snappin");

#[test]
fn cli_language_uses_system_preferences_and_saved_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let help = |key: &str, value: &str| {
        let mut cmd = Command::new(EXE);
        cmd.env_clear()
            .env("XDG_CONFIG_HOME", dir.path())
            .env(key, value)
            .arg("--help");
        String::from_utf8(ok(cmd)).unwrap()
    };
    assert!(help("LANG", "zh_CN.UTF-8").contains("打开控制台"));
    assert!(help("LC_MESSAGES", "en_GB.UTF-8").contains("Open the control panel"));
    assert!(help("LANGUAGE", "fr:zh_Hans:en").contains("打开控制台"));
    assert!(help("LANG", "ja_JP.UTF-8").contains("Open the control panel"));
    let folder = dir.path().join("snappin");
    fs::create_dir(&folder).unwrap();
    let file = folder.join("settings.json");
    fs::write(&file, r#"{"language":"en"}"#).unwrap();
    assert!(help("LANG", "zh_CN.UTF-8").contains("Open the control panel"));
    fs::write(&file, r#"{"language":"zh-CN"}"#).unwrap();
    assert!(help("LANG", "en_US.UTF-8").contains("打开控制台"));
}

#[derive(Default)]
struct Driver {
    ime_active: bool,
    serial: u32,
}
delegate_noop!(Driver: Manager);
delegate_noop!(Driver: Pointer);

struct Mouse {
    conn: Connection,
    pointer: Pointer,
    w: u32,
    h: u32,
    born: Instant,
}

fn delay(ms: u64) {
    sleep(Duration::from_millis(ms))
}

impl Mouse {
    fn new(socket: &Path, w: u32, h: u32) -> Self {
        let conn = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
        let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
        let qh = queue.handle();
        let manager: Manager = globals.bind(&qh, 1..=1, ()).unwrap();
        let pointer = manager.create_virtual_pointer(None, &qh, ());
        conn.roundtrip().unwrap();
        Self {
            conn,
            pointer,
            w,
            h,
            born: Instant::now(),
        }
    }

    fn stamp(&self) -> u32 {
        self.born.elapsed().as_millis() as u32
    }
    fn frame(&self) {
        self.pointer.frame();
        self.conn.roundtrip().unwrap();
        delay(35)
    }
    fn to(&self, x: u32, y: u32) {
        self.pointer
            .motion_absolute(self.stamp(), x, y, self.w, self.h);
        self.frame();
    }
    fn button(&self, id: u32, state: ButtonState) {
        self.pointer.button(self.stamp(), 0x110 + id, state);
        self.frame();
    }
    fn drag(&self, x0: u32, y0: u32, x1: u32, y1: u32) {
        self.to(x0, y0);
        self.button(0, ButtonState::Pressed);
        self.to(x1, y1);
        self.button(0, ButtonState::Released);
        delay(70);
    }
    fn click(&self, x: u32, y: u32) {
        self.drag(x, y, x, y)
    }
    fn wheel(&self, n: i32) {
        self.pointer.axis_source(AxisSource::Wheel);
        self.pointer
            .axis_discrete(self.stamp(), Axis::VerticalScroll, 15. * n as f64, n);
        self.frame();
    }
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Lab {
    processes: Vec<ChildGuard>,
    root: TempDir,
    display: PathBuf,
    niri: Option<PathBuf>,
}

fn await_path(dir: &Path, prefix: &str, skip: &Path) -> PathBuf {
    let until = Instant::now() + Duration::from_secs(6);
    loop {
        for item in fs::read_dir(dir).unwrap().flatten() {
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(prefix) && !name.ends_with(".lock") && item.path() != skip {
                return item.path();
            }
        }
        assert!(
            Instant::now() < until,
            "waiting for {prefix} in {dir:?} timed out"
        );
        delay(30);
    }
}

fn ok(mut command: Command) -> Vec<u8> {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("starting {command:?}: {e}"));
    assert!(
        out.status.success(),
        "command {:?} failed: {}",
        command.get_args(),
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

impl Lab {
    fn command(&self, bin: &str) -> Command {
        let root = self.root.path();
        let mut c = Command::new(bin);
        c.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env("XDG_RUNTIME_DIR", root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("SNAPPIN_SAVE_DIR", root.join("shots"))
            .env("SNAPPIN_NO_TRAY", "1")
            .env("XDG_SESSION_TYPE", "wayland")
            .env(
                "XDG_CURRENT_DESKTOP",
                if self.niri.is_some() { "niri" } else { "sway" },
            )
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/no-bus", root.display()),
            )
            .env("WLR_BACKENDS", "headless")
            .env("WLR_RENDERER", "pixman")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env("LANG", "C.UTF-8")
            .env("GSETTINGS_BACKEND", "memory")
            .env("GTK_A11Y", "none")
            .env("GSK_RENDERER", "cairo")
            .env("RUST_LOG", "warn");
        let mesa = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
        if Path::new(mesa).exists() {
            c.env("__EGL_VENDOR_LIBRARY_FILENAMES", mesa);
        }
        if let Some(file) = self.display.file_name() {
            c.env("WAYLAND_DISPLAY", file);
        }
        if let Some(socket) = &self.niri {
            c.env("NIRI_SOCKET", socket);
        }
        c
    }

    fn spawn(&mut self, mut cmd: Command) {
        let child = cmd
            .stdout(Stdio::null())
            .spawn()
            .unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
        self.processes.push(ChildGuard(child));
    }

    fn create(nested: bool) -> Self {
        let root = tempfile::Builder::new()
            .prefix("snappin-test-")
            .tempdir()
            .unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let dir = root.path().to_owned();
        let mut lab = Self {
            processes: vec![],
            root,
            display: PathBuf::new(),
            niri: None,
        };
        let layout = if nested {
            "output HEADLESS-1 mode 1440x900 pos 0 0 scale 1"
        } else {
            "output HEADLESS-1 mode 1280x960 scale 1.25 pos -1024 0\noutput HEADLESS-2 mode 1200x800 scale 1 pos 0 0"
        };
        let config = dir.join("sway.conf");
        fs::write(
            &config,
            format!("seat seat0 fallback true\nswaybg_command -\ndefault_border none\nxwayland disable\n{layout}\n"),
        )
        .unwrap();
        let mut sway = lab.command("sway");
        sway.arg("-c")
            .arg(config)
            .env("WLR_HEADLESS_OUTPUTS", if nested { "1" } else { "2" });
        lab.spawn(sway);
        lab.display = await_path(&dir, "wayland-", Path::new(""));
        delay(150);
        if nested {
            fs::create_dir_all(dir.join("config/niri")).unwrap();
            let config = dir.join("config/niri/config.kdl");
            // This display is entirely Wayland. Keep test X11 sockets out of /tmp.
            fs::write(&config,"xwayland-satellite { off; }\nlayout {\n background-color \"#202A3B\"\n gaps 0\n focus-ring { off; }\n}\nhotkey-overlay { skip-at-startup; }\nanimations { off; }\n").unwrap();
            let mut cmd = lab.command("niri");
            cmd.arg("-c").arg(config);
            lab.spawn(cmd);
            lab.display = await_path(&dir, "wayland-", &lab.display);
            lab.niri = Some(await_path(&dir, "niri.wayland-", Path::new("")));
            delay(400);
        }
        if !nested {
            let mut kb = lab.command("wtype");
            kb.args(["-s", "45000"]);
            lab.spawn(kb);
            delay(150);
        }
        lab
    }

    fn run(&self, bin: &str, args: &[&str]) -> Vec<u8> {
        let mut c = self.command(bin);
        c.args(args);
        ok(c)
    }

    fn start(&mut self, action: &str) {
        let mut c = self.command(EXE);
        c.arg(action);
        self.spawn(c);
        delay(550);
        assert!(
            self.processes
                .last_mut()
                .unwrap()
                .0
                .try_wait()
                .unwrap()
                .is_none()
        );
    }

    fn app(&self, action: &str) {
        let mut c = self.command("timeout");
        c.args(["4", EXE, action]);
        ok(c);
        delay(160);
    }

    fn key(&self, k: &str) {
        if let Some(key) = k.strip_prefix("ctrl+") {
            self.run(
                "wtype",
                &["-s", "55", "-M", "ctrl", "-k", key, "-m", "ctrl"],
            );
        } else {
            self.run("wtype", &["-k", k]);
        }
        delay(110);
    }

    fn configure(&self, cmd: &str) {
        let socket = await_path(self.root.path(), "sway-ipc.", Path::new(""));
        let bytes = self.run("swaymsg", &["-s", socket.to_str().unwrap(), "-r", cmd]);
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(json[0]["success"].as_bool().unwrap(), "{json}");
        delay(200);
    }
    fn image(&self) -> RgbaImage {
        image::load_from_memory(&self.run("grim", &["-"]))
            .unwrap()
            .into_rgba8()
    }

    fn clipboard(&self) -> RgbaImage {
        image::load_from_memory(&self.run("timeout", &["4", "wl-paste", "-n", "-t", "image/png"]))
            .expect("PNG from SnapPin")
            .into_rgba8()
    }

    fn copy_text(&mut self, text: &str) {
        let mut cmd = self.command("wl-copy");
        cmd.args(["--foreground", "--type", "text/plain;charset=utf-8"])
            .stdin(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        self.processes.push(ChildGuard(child));
        delay(80);
    }

    fn pattern(&mut self) {
        let path = self.root.path().join("pattern.png");
        let pixels = RgbaImage::from_fn(1440, 900, |x, y| {
            Rgba([
                (x / 7) as u8,
                (y / 4) as u8,
                if x < 720 { 210 } else { 35 },
                255,
            ])
        });
        pixels.save(&path).unwrap();
        let mut viewer = self.command("imv-wayland");
        viewer.arg(&path);
        self.spawn(viewer);
        delay(460);
        self.run("niri", &["msg", "action", "fullscreen-window"]);
        delay(190);
    }
}

#[test]
#[ignore = "requires headless sway, wtype and wl-clipboard"]
fn mixed_dpi_and_negative_origin() {
    let mut lab = Lab::create(false);
    let mouse = Mouse::new(&lab.display, 2224, 800);
    lab.start("snip");
    mouse.drag(160, 200, 560, 440);
    if let Some(dir) = std::env::var_os("SNAPPIN_TEST_OUT") {
        lab.image().save(Path::new(&dir).join("mixed.png")).unwrap();
    }
    lab.key("ctrl+c");
    assert_eq!(lab.clipboard().dimensions(), (500, 300));
    lab.app("snip");
    mouse.drag(1400, 610, 1100, 400);
    lab.key("ctrl+c");
    assert_eq!(lab.clipboard().dimensions(), (300, 210));
    lab.app("snip");
    mouse.drag(824, 100, 1224, 500);
    lab.key("ctrl+c");
    assert_eq!(lab.clipboard().dimensions(), (500, 500));
    lab.app("quit");
}

#[track_caller]
fn same(actual: &RgbaImage, expected: &RgbaImage) {
    assert_eq!(actual.dimensions(), expected.dimensions());
    let different = actual
        .pixels()
        .zip(expected.pixels())
        .filter(|(a, b)| a != b)
        .count();
    if different > 0 {
        eprintln!(
            "pixel differences {:?}",
            actual
                .enumerate_pixels()
                .filter(|(x, y, p)| **p != *expected.get_pixel(*x, *y))
                .take(5)
                .collect::<Vec<_>>()
        )
    }
    assert_eq!(
        different, 0,
        "unexpected differences from the independent capture"
    );
}

#[test]
#[ignore = "requires sway, niri, imv-wayland, grim, wl-clipboard and wtype"]
fn niri_capture_clipboard_and_pins() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    let baseline = lab.image();
    assert!(baseline.get_pixel(300, 200)[2] > 180);
    let region = imageops::crop_imm(&baseline, 100, 120, 440, 240).to_image();
    lab.start("hub");
    mouse.click(533, 346);
    delay(250);
    mouse.drag(540, 360, 100, 120);
    lab.key("ctrl+c");
    same(&lab.clipboard(), &region);
    lab.app("paste");
    mouse.to(80, 500);
    let with_pin = lab.image();
    same(
        &imageops::crop_imm(&with_pin, 500, 330, 440, 240).to_image(),
        &region,
    );
    mouse.drag(653, 490, 948, 594);
    mouse.to(100, 350);
    same(
        &imageops::crop_imm(&lab.image(), 795, 434, 440, 240).to_image(),
        &region,
    );
    lab.app("toggle");
    same(&lab.image(), &baseline);
    lab.app("toggle");
    mouse.to(920, 560);
    mouse.wheel(-1);
    mouse.to(270, 190);
    assert_ne!(
        lab.image().get_pixel(787, 445),
        baseline.get_pixel(787, 445)
    );
    lab.app("snip");
    mouse.drag(745, 397, 1255, 640);
    lab.key("ctrl+s");
    delay(200);
    let file = fs::read_dir(lab.root.path().join("shots"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    same(
        &image::open(file).unwrap().into_rgba8(),
        &imageops::crop_imm(&baseline, 745, 397, 510, 243).to_image(),
    );
    lab.app("snip");
    mouse.drag(100, 120, 540, 360);
    lab.key("d");
    mouse.drag(200, 150, 340, 190);
    lab.key("ctrl+z");
    lab.key("ctrl+y");
    lab.key("ctrl+c");
    let mut expected = region.clone();
    for y in 30..70 {
        for x in 100..240 {
            expected.put_pixel(x, y, Rgba([255, 74, 91, 255]));
        }
    }
    same(&lab.clipboard(), &expected);
    lab.app("snip");
    mouse.to(872, 469);
    lab.key("c");
    let [r, g, b, _] = baseline.get_pixel(872, 469).0;
    assert_eq!(
        lab.run("wl-paste", &["-n"]),
        format!("#{r:02X}{g:02X}{b:02X}").as_bytes()
    );
    lab.app("paste");
    mouse.to(60, 100);
    assert_eq!(lab.image().get_pixel(640, 405).0, [r, g, b, 255]);
    lab.copy_text("对照笔记\nSnapPin");
    lab.app("paste");
    mouse.to(740, 480);
    mouse.click(740, 480);
    lab.key("ctrl+c");
    let note = lab.clipboard();
    assert!(note.width() > 100 && note.height() > 85);
    assert_eq!(note.get_pixel(0, 0).0, [255, 249, 220, 255]);
    lab.app("snip");
    lab.key("Escape");
    same(&lab.clipboard(), &note);
    lab.app("quit");
    same(&lab.image(), &baseline);
}

use wayland_client::{
    Dispatch, QueueHandle,
    globals::GlobalListContents,
    protocol::wl_registry::{self, WlRegistry},
};
impl Dispatch<WlRegistry, GlobalListContents> for Driver {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        while let Some(child) = self.processes.pop() {
            drop(child)
        }
    }
}

#[test]
#[ignore = "requires sway, niri, imv-wayland, grim, wl-clipboard and wtype"]
fn save_failure_retains_editable_selection() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    let baseline = lab.image();
    let output = lab.root.path().join("shots");
    // A file in place of a writable directory fails even under elevated CI.
    fs::write(&output, "untouched").unwrap();
    lab.start("snip");
    mouse.drag(100, 180, 640, 420);
    lab.key("d");
    mouse.drag(200, 215, 404, 280);
    lab.key("ctrl+s");
    delay(180);
    assert_eq!(fs::read(&output).unwrap(), b"untouched");
    fs::remove_file(output).unwrap();
    lab.key("ctrl+z");
    lab.key("ctrl+c");
    same(
        &lab.clipboard(),
        &imageops::crop_imm(&baseline, 100, 180, 540, 240).to_image(),
    );
    lab.app("snip");
    mouse.drag(236, 142, 840, 472);
    lab.key("t");
    mouse.click(410, 218);
    lab.copy_text("今日计划");
    lab.key("ctrl+v");
    lab.key("Return");
    lab.key("ctrl+s");
    lab.app("quit");
    let file = fs::read_dir(lab.root.path().join("shots"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let annotated = image::open(file).unwrap().into_rgba8();
    let region = imageops::crop_imm(&baseline, 236, 142, 604, 330).to_image();
    assert_eq!(annotated.dimensions(), region.dimensions());
    assert!(
        annotated
            .pixels()
            .zip(region.pixels())
            .filter(|(a, b)| a != b)
            .count()
            > 100
    );
}

#[test]
#[ignore = "requires niri with visible window geometry, sway, imv-wayland, grim, wl-clipboard and wtype"]
fn niri_smart_window_selection() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    lab.run("niri", &["msg", "action", "fullscreen-window"]);
    lab.run("niri", &["msg", "action", "toggle-window-floating"]);
    lab.run("niri", &["msg", "action", "set-window-width", "648"]);
    lab.run("niri", &["msg", "action", "set-window-height", "510"]);
    lab.run(
        "niri",
        &[
            "msg",
            "action",
            "move-floating-window",
            "-x",
            "250",
            "-y",
            "160",
        ],
    );
    delay(270);
    let layout: serde_json::Value =
        serde_json::from_slice(&lab.run("niri", &["msg", "-j", "windows"])).unwrap();
    eprintln!("visible geometry {}", layout[0]["layout"]);
    let before = lab.image();
    lab.start("snip");
    mouse.click(515, 410);
    lab.key("ctrl+c");
    same(
        &lab.clipboard(),
        &imageops::crop_imm(&before, 250, 160, 648, 510).to_image(),
    );
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, swaymsg, imv-wayland, grim, wtype and wl-clipboard"]
fn rotated_output_and_layout_change() {
    let mut lab = Lab::create(false);
    lab.configure("output HEADLESS-1 disable");
    lab.configure("output HEADLESS-2 transform 90");
    let path = lab.root.path().join("rotation.png");
    RgbaImage::from_fn(800, 1200, |x, y| {
        Rgba([(x / 4) as u8, (y / 6) as u8, (x % 255) as u8, 255])
    })
    .save(&path)
    .unwrap();
    let mut viewer = lab.command("imv-wayland");
    viewer.arg("-f").arg(&path);
    lab.spawn(viewer);
    delay(340);
    let mouse = Mouse::new(&lab.display, 800, 1200);
    lab.start("daemon");
    for transform in [
        "90",
        "270",
        "flipped-90",
        "flipped-270",
        "180",
        "flipped",
        "flipped-180",
        "normal",
    ] {
        lab.configure(&format!("output HEADLESS-2 transform {transform}"));
        lab.app("daemon"); // dismiss the previous notification before taking a reference frame
        let before = lab.image();
        assert_ne!(before.get_pixel(370, 300), before.get_pixel(433, 385));
        lab.app("snip");
        mouse.to(391, 341);
        lab.key("ctrl+a");
        lab.key("ctrl+c");
        eprintln!("compare transform {transform} {:?}", before.dimensions());
        same(&lab.clipboard(), &before);
    }
    lab.app("snip");
    lab.configure("output HEADLESS-2 scale 1.25");
    // A mode switch cancels an obsolete capture, releasing exclusive input.
    let after = lab.image();
    lab.app("snip");
    lab.key("Escape");
    same(&lab.image(), &after);
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri and grim"]
fn niri_language_preference_switches_live_and_survives_restart() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let settings = lab.root.path().join("config/snappin/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, r#"{"history":false,"include_pointer":true}"#).unwrap();
    let niri = lab.root.path().join("config/niri/config.kdl");
    let original = fs::read(&niri).unwrap();
    let check = |expected: &str| {
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!(saved["language"], expected);
        assert_eq!(saved["history"], false);
        assert_eq!(saved["include_pointer"], true);
        assert_eq!(fs::read(&niri).unwrap(), original);
    };
    let title = |lab: &Lab, name: &str| {
        mouse.to(80, 70);
        let frame = lab.image();
        preview(&frame, name, 342, 155, 756, 590);
        imageops::crop_imm(&frame, 480, 233, 220, 45).to_image()
    };
    lab.start("hub");
    mouse.click(931, 257);
    let en = title(&lab, "settings-system.png");
    mouse.click(786, 361);
    let zh = title(&lab, "settings-zh.png");
    assert_ne!(en, zh);
    check("zh-CN");
    lab.app("quit");
    lab.start("hub");
    title(&lab, "control-zh.png");
    mouse.click(931, 257);
    same(&title(&lab, "settings-restored.png"), &zh);
    mouse.click(920, 361);
    same(&title(&lab, "settings-en.png"), &en);
    check("en");
    mouse.click(650, 361);
    same(&title(&lab, "settings-follow.png"), &en);
    check("system");
    lab.app("quit");
    let mut app = lab.command(EXE);
    app.arg("hub").env("LANGUAGE", "zh_CN");
    lab.spawn(app);
    delay(550);
    mouse.click(931, 257);
    same(&title(&lab, "settings-system-zh.png"), &zh);
    check("system");
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, grim, gio and desktop-file-validate"]
fn niri_start_at_login_is_quiet_reversible_and_respects_external_changes() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let root = lab.root.path().to_owned();
    let config = root.join("config/niri/config.kdl");
    let original = fs::read(&config).unwrap();
    let entry = root.join("config/autostart/snappin.desktop");
    let exe = root.join("应用 程序 (1)/snappin");
    fs::create_dir(exe.parent().unwrap()).unwrap();
    fs::copy(EXE, &exe).unwrap();
    let desktop = lab.image();
    lab.spawn(lab.command(exe.to_str().unwrap()));
    delay(550);
    mouse.click(931, 257);
    let switch = |lab: &Lab| {
        mouse.to(80, 70);
        imageops::crop_imm(&lab.image(), 946, 532, 44, 28).to_image()
    };
    let off = switch(&lab);
    assert!(!entry.parent().unwrap().exists());
    mouse.click(969, 546);
    let on = switch(&lab);
    assert_ne!(off, on);
    let registered = fs::read_to_string(&entry).unwrap();
    assert!(registered.contains(&format!("Exec=\"{}\" daemon\n", exe.display())));
    lab.run("desktop-file-validate", &[entry.to_str().unwrap()]);
    assert!(!root.join("config/snappin/settings.json").exists());
    lab.app("quit");
    let session = await_path(&root, "snappin-", Path::new(""));
    assert!(!session.join("control.sock").exists());

    // Let a desktop entry parser launch the program, including the quoted path.
    let result = lab
        .command("gio")
        .arg("launch")
        .arg(&entry)
        .status()
        .unwrap();
    assert!(result.success());
    await_path(&session, "control.sock", Path::new(""));
    delay(350);
    same(&lab.image(), &desktop);
    lab.app("hub");
    mouse.click(931, 257);
    same(&switch(&lab), &on);
    mouse.click(480, 546);
    same(&switch(&lab), &off);
    assert!(!entry.exists());

    // A user edit after the panel opened must not be overwritten, even on retry.
    let custom = format!("{registered}Hidden=true\n");
    fs::write(&entry, &custom).unwrap();
    mouse.click(968, 546);
    mouse.click(968, 546);
    assert_eq!(fs::read_to_string(&entry).unwrap(), custom);
    fs::remove_file(&entry).unwrap();
    lab.app("hub");
    mouse.click(931, 257);
    same(&switch(&lab), &off);
    assert_eq!(fs::read(&config).unwrap(), original);
    assert!(!entry.exists());
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, grim, wtype, wl-clipboard, dbus-daemon and gdbus"]
fn tray_on_private_bus() {
    let mut lab = Lab::create(true);
    let address = format!("unix:path={}/private-bus", lab.root.path().display());
    let mut bus = lab.command("dbus-daemon");
    bus.args([
        "--session",
        "--nofork",
        "--nopidfile",
        &format!("--address={address}"),
    ]);
    lab.spawn(bus);
    await_path(lab.root.path(), "private-bus", Path::new(""));
    let before = lab.image();
    let mut app = lab.command(EXE);
    app.arg("daemon")
        .env("LANGUAGE", "zh_CN")
        .env_remove("SNAPPIN_NO_TRAY")
        .env("DBUS_SESSION_BUS_ADDRESS", &address);
    lab.spawn(app);
    let name = format!(
        "org.kde.StatusNotifierItem-{}-1",
        lab.processes.last().unwrap().0.id()
    );
    lab.run(
        "gdbus",
        &["wait", "--address", &address, "--timeout", "4", &name],
    );
    let call = |lab: &Lab, path: &str, method: &str, args: &[&str]| {
        let mut cmd = lab.command("gdbus");
        cmd.args([
            "call",
            "--address",
            &address,
            "--timeout",
            "4",
            "--dest",
            &name,
            "--object-path",
            path,
            "--method",
            method,
        ])
        .args(args);
        let result = ok(cmd);
        delay(210);
        String::from_utf8(result).unwrap()
    };
    let menu = call(
        &lab,
        "/MenuBar",
        "com.canonical.dbusmenu.GetLayout",
        &["0", "1", "[]"],
    );
    assert!(
        menu.contains("截取屏幕") && menu.contains("解除鼠标穿透") && menu.contains("全局快捷键"),
        "{menu}"
    );
    call(
        &lab,
        "/StatusNotifierItem",
        "org.kde.StatusNotifierItem.Activate",
        &["0", "0"],
    );
    assert_ne!(lab.image().get_pixel(510, 346), before.get_pixel(510, 346));
    let mouse = Mouse::new(&lab.display, 1440, 900);
    mouse.click(931, 257);
    mouse.click(920, 361);
    let menu = call(
        &lab,
        "/MenuBar",
        "com.canonical.dbusmenu.GetLayout",
        &["0", "1", "[]"],
    );
    assert!(
        menu.contains("Capture")
            && menu.contains("Disable click-through")
            && menu.contains("Global shortcuts")
            && !menu.contains("截取屏幕"),
        "{menu}"
    );
    mouse.click(650, 361);
    let menu = call(
        &lab,
        "/MenuBar",
        "com.canonical.dbusmenu.GetLayout",
        &["0", "1", "[]"],
    );
    assert!(
        menu.contains("截取屏幕") && !menu.contains("Global shortcuts"),
        "{menu}"
    );
    lab.key("Escape");
    same(&lab.image(), &before);
    lab.copy_text("#1267DE");
    call(
        &lab,
        "/StatusNotifierItem",
        "org.kde.StatusNotifierItem.SecondaryActivate",
        &["0", "0"],
    );
    assert_eq!(lab.image().get_pixel(640, 390).0, [18, 103, 222, 255]);
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, grim, wtype and wl-clipboard"]
fn niri_pin_transforms_edit_and_passthrough() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let original = RgbaImage::from_fn(420, 240, |x, y| Rgba([(x / 2) as u8, y as u8, 228, 255]));
    let path = lab.root.path().join("sample file.png");
    original.save(&path).unwrap();
    let baseline = lab.image();
    lab.start("daemon");
    lab.run(EXE, &["pin", path.to_str().unwrap()]);
    delay(250);
    mouse.click(695, 454);
    lab.key("2");
    lab.key("3");
    lab.key("ctrl+c");
    let rotated = imageops::rotate90(&original);
    same(&lab.clipboard(), &imageops::flip_horizontal(&rotated));
    lab.key("3");
    lab.key("1");
    lab.key("ctrl+minus");
    mouse.to(40, 40);
    let faded = lab.image();
    assert_ne!(faded.get_pixel(560, 388), original.get_pixel(50, 58));
    mouse.click(694, 449);
    lab.key("0");
    lab.key("x");
    mouse.drag(710, 415, 932, 572);
    mouse.to(60, 60);
    same(
        &imageops::crop_imm(&lab.image(), 510, 330, 420, 240).to_image(),
        &original,
    );
    lab.app("unlock");
    mouse.drag(690, 430, 974, 570);
    mouse.to(60, 60);
    same(
        &imageops::crop_imm(&lab.image(), 794, 470, 420, 240).to_image(),
        &original,
    );
    mouse.click(1000, 600);
    lab.key("space");
    lab.key("d");
    mouse.drag(620, 380, 790, 500);
    lab.key("Return");
    mouse.click(876, 521);
    lab.key("ctrl+c");
    let updated = lab.clipboard();
    assert_eq!(updated.dimensions(), original.dimensions());
    assert_eq!(updated.get_pixel(210, 120).0, [255, 74, 91, 255]);
    assert_eq!(updated.get_pixel(15, 215), original.get_pixel(15, 215));
    lab.key("ctrl+w");
    lab.app("daemon");
    same(&lab.image(), &baseline);
    lab.app("restore");
    mouse.to(28, 28);
    same(
        &imageops::crop_imm(&lab.image(), 794, 470, 420, 240).to_image(),
        &updated,
    );
    lab.app("quit");
}

fn preview(frame: &RgbaImage, name: &str, x: u32, y: u32, w: u32, h: u32) {
    if let Some(dir) = std::env::var_os("SNAPPIN_TEST_OUT") {
        imageops::crop_imm(frame, x, y, w, h)
            .to_image()
            .save(Path::new(&dir).join(name))
            .unwrap();
    }
}

fn landscape(lab: &mut Lab) {
    let scene = lab.root.path().join("landscape.png");
    lab.run(
        "rsvg-convert",
        &["tests/landscape.svg", "-o", scene.to_str().unwrap()],
    );
    let mut viewer = lab.command("imv-wayland");
    viewer.arg(&scene);
    lab.spawn(viewer);
    delay(420);
    lab.run("niri", &["msg", "action", "fullscreen-window"]);
    delay(200);
}

// Documentation images are crops of real compositor frames, never mockups.
// Use only the synthetic scene in this repository as the desktop.
#[test]
#[ignore = "requires headless sway, niri, imv-wayland, grim, wl-clipboard, wtype and rsvg-convert"]
fn niri_walkthrough() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    landscape(&mut lab);
    lab.start("hub");
    mouse.to(90, 70);
    preview(&lab.image(), "control.png", 342, 155, 756, 590);
    mouse.click(931, 257);
    mouse.click(708, 314);
    mouse.to(90, 70);
    preview(&lab.image(), "global-shortcuts.png", 342, 155, 756, 590);
    lab.app("hub");
    lab.key("F1");
    delay(200);
    mouse.to(647, 300);
    preview(&lab.image(), "magnifier.png", 455, 180, 490, 346);
    mouse.drag(210, 151, 1230, 671);
    lab.key("n");
    lab.key("Tab");
    mouse.click(705, 764); // gold
    mouse.click(384, 392);
    mouse.click(1050, 581);
    lab.key("Tab");
    mouse.click(833, 764); // white
    lab.key("t");
    for (x, y, label) in [(409, 377, "候鸟群"), (1075, 566, "落日余晖")] {
        mouse.click(x, y);
        lab.copy_text(label);
        lab.key("ctrl+v");
        lab.key("Return");
    }
    lab.key("a");
    mouse.drag(492, 388, 615, 316);
    mouse.drag(1024, 580, 939, 547);
    lab.key("o");
    mouse.drag(598, 241, 761, 340);
    lab.key("Tab");
    mouse.to(1310, 385);
    preview(&lab.image(), "capture.png", 82, 70, 1276, 765);
    lab.key("ctrl+t");
    mouse.to(86, 64);
    lab.run("niri", &["msg", "action", "close-window"]);
    delay(250);
    mouse.drag(346, 212, 205, 239);
    lab.copy_text("#8581BD");
    lab.app("paste");
    mouse.drag(740, 468, 1179, 336);
    lab.copy_text("周六 · 拍摄计划\n17:30  湖岸集合\n18:10  日落延时");
    lab.app("paste");
    mouse.drag(765, 498, 1196, 580);
    mouse.to(440, 481);
    let pins = lab.image();
    preview(&pins, "pins.png", 0, 84, 1440, 714);
    assert_eq!(pins.get_pixel(1197, 279).0, [133, 129, 189, 255]);
    assert_eq!(pins.get_pixel(1168, 514).0, [255, 249, 220, 255]);
    mouse.click(406, 498);
    lab.key("ctrl+c");
    let exported = lab.clipboard();
    assert_eq!(exported.dimensions(), (1020, 520));
    assert_eq!(exported.get_pixel(180, 239).0, [255, 215, 71, 255]);
    same(
        &imageops::crop_imm(&pins, 69, 178, 852, 520).to_image(),
        &imageops::crop_imm(&exported, 0, 0, 852, 520).to_image(),
    );
    lab.app("hub");
    preview(&lab.image(), "with-pins.png", 342, 155, 756, 590);
    mouse.click(848, 257);
    mouse.click(891, 257);
    mouse.to(74, 51);
    preview(&lab.image(), "shortcuts.png", 342, 155, 756, 590);
    lab.app("quit");
}

use wayland_client::protocol::wl_seat::WlSeat;
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2 as ImeManager,
    zwp_input_method_v2::{self as ime, ZwpInputMethodV2 as TestIme},
};
delegate_noop!(Driver: ignore WlSeat);
delegate_noop!(Driver: ImeManager);

impl Dispatch<TestIme, ()> for Driver {
    fn event(
        state: &mut Self,
        _: &TestIme,
        event: ime::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ime::Event::Activate => state.ime_active = true,
            ime::Event::Deactivate => state.ime_active = false,
            ime::Event::Done => state.serial += 1,
            ime::Event::Unavailable => panic!("input method unavailable on private display"),
            _ => {}
        }
    }
}

#[test]
#[ignore = "requires sway, niri with input-method-v2, wtype, wl-clipboard and grim"]
fn niri_input_method_preedit_and_commit() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let conn = Connection::from_socket(UnixStream::connect(&lab.display).unwrap()).unwrap();
    let (globals, mut queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=7, ()).unwrap();
    let manager: ImeManager = globals.bind(&qh, 1..=1, ()).unwrap();
    let ime = manager.get_input_method(&seat, &qh, ());
    let mut driver = Driver::default();
    queue.roundtrip(&mut driver).unwrap();
    lab.start("snip");
    let type_at = || {
        mouse.drag(100, 175, 750, 495);
        lab.key("t");
        mouse.click(175, 225);
        mouse.to(120, 375);
    };
    type_at();
    queue.roundtrip(&mut driver).unwrap();
    assert!(driver.ime_active);
    let initial = lab.image();
    ime.set_preedit_string("nihao".into(), 5, 5);
    ime.commit(driver.serial);
    queue.roundtrip(&mut driver).unwrap();
    delay(130);
    let preedit = lab.image();
    assert!(
        preedit
            .pixels()
            .zip(initial.pixels())
            .filter(|(a, b)| a != b)
            .count()
            > 30
    );
    ime.set_preedit_string(String::new(), 0, 0);
    ime.commit_string("你好，世界".into());
    ime.commit(driver.serial);
    queue.roundtrip(&mut driver).unwrap();
    delay(130);
    lab.key("Return");
    queue.roundtrip(&mut driver).unwrap();
    assert!(!driver.ime_active);
    lab.key("ctrl+c");
    let composed = lab.clipboard();
    assert_eq!(composed.dimensions(), (650, 320));
    let background = composed.get_pixel(0, 0);
    assert!(composed.pixels().filter(|c| *c != background).count() > 170);
    // A committed phrase must render exactly once, without the preedit.
    lab.app("snip");
    type_at();
    lab.copy_text("你好，世界");
    lab.key("ctrl+v");
    lab.key("Return");
    lab.key("ctrl+c");
    same(&lab.clipboard(), &composed);
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, grim, wtype and zenity"]
fn niri_local_file_dialogs() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let original = RgbaImage::from_fn(420, 240, |x, y| Rgba([(x / 2) as u8, y as u8, 210, 255]));
    let source = lab.root.path().join("sample file.png");
    original.save(&source).unwrap();
    let folder = lab.root.path().join("local photos");
    fs::create_dir(&folder).unwrap();
    let choose = |lab: &Lab, path: &Path, kind: &str| {
        delay(440);
        lab.key("ctrl+l");
        lab.run("wtype", &["-d", "2", path.to_str().unwrap()]);
        delay(180);
        preview(
            &lab.image(),
            &format!("chooser-{kind}.png"),
            0,
            0,
            1440,
            900,
        );
        lab.key("Return");
        delay(1480);
    };
    lab.start("hub");
    mouse.click(782, 648);
    choose(&lab, &source, "open");
    mouse.to(25, 25);
    let screen = lab.image();
    preview(&screen, "result-open.png", 0, 0, 1440, 900);
    same(
        &imageops::crop_imm(&screen, 510, 330, 420, 240).to_image(),
        &original,
    );
    lab.app("hub");
    mouse.click(931, 257);
    mouse.click(876, 578);
    choose(&lab, &folder, "dir");
    let settings = lab.root.path().join("config/snappin/settings.json");
    let content =
        || serde_json::from_slice::<serde_json::Value>(&fs::read(&settings).unwrap()).unwrap();
    preview(&lab.image(), "result-dir.png", 0, 0, 1440, 900);
    assert_eq!(content()["save_dir"], folder.to_str().unwrap());
    lab.key("Escape");
    mouse.click(605, 440);
    lab.key("ctrl+s");
    delay(240);
    let file = fs::read_dir(&folder)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    same(&image::open(file).unwrap().into_rgba8(), &original);
    lab.app("hub");
    mouse.click(931, 257);
    mouse.click(980, 579);
    delay(80);
    assert!(content()["save_dir"].is_null());
    lab.key("ctrl+o");
    delay(450);
    lab.key("Escape");
    delay(200);
    mouse.to(74, 54);
    // A cancelled file dialog should return to the control panel.
    assert_hub(&lab.image(), false);
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, swaymsg, grim, wtype and wl-clipboard"]
fn small_display_uses_matching_hit_regions() {
    let mut lab = Lab::create(false);
    lab.configure("output HEADLESS-1 disable");
    lab.configure("output HEADLESS-2 mode 480x360");
    let mouse = Mouse::new(&lab.display, 480, 360);
    lab.start("hub");
    let hub = lab.image();
    preview(&hub, "small.png", 0, 0, 480, 360);
    assert_hub(&hub, false);
    mouse.click(396, 38);
    mouse.click(289, 114);
    preview(&lab.image(), "small-language.png", 0, 0, 480, 360);
    let saved = fs::read(lab.root.path().join("config/snappin/settings.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["language"],
        "zh-CN"
    );
    let login = lab.root.path().join("config/autostart/snappin.desktop");
    mouse.click(423, 251);
    assert!(login.is_file());
    mouse.click(423, 251);
    assert!(!login.exists());
    lab.app("hub");
    mouse.click(130, 97);
    delay(220);
    preview(&lab.image(), "small-hint.png", 0, 0, 480, 360);
    mouse.drag(33, 39, 422, 195);
    preview(&lab.image(), "small-region.png", 0, 0, 480, 360);
    lab.key("ctrl+c");
    assert_eq!(lab.clipboard().dimensions(), (389, 156));
    lab.app("quit");
}

// Reproduce the target screen sizes without accessing any physical output.
// Uses more memory than the smaller smoke tests. Keep test-threads at one.
#[test]
#[ignore = "requires headless sway, swaymsg, wtype and about 1 GiB of free memory"]
fn workstation_three_outputs() {
    let mut lab = Lab::create(false);
    lab.configure("create_output");
    lab.configure("output HEADLESS-1 mode 3840x2160 scale 1.25 pos -3072 0");
    lab.configure("output HEADLESS-2 mode 3440x1440 scale 1 pos 0 0");
    lab.configure("output HEADLESS-3 mode 2560x1440 scale 1 pos 3440 0");
    let _mouse = Mouse::new(&lab.display, 9072, 1728);
    fs::create_dir(lab.root.path().join("shots")).unwrap();
    let start = Instant::now();
    lab.start("snip");
    delay(930);
    lab.run(
        "wtype",
        &[
            "-M", "ctrl", "-M", "shift", "-k", "a", "-m", "shift", "-m", "ctrl",
        ],
    );
    delay(360);
    lab.key("ctrl+s");
    let shots = lab.root.path().join("shots");
    let path = await_path(&shots, "SnapPin-", Path::new(""));
    eprintln!(
        "3 output capture and export including input delays {:?}",
        start.elapsed()
    );
    let png = image::open(path).unwrap().into_rgba8();
    assert_eq!(png.dimensions(), (11340, 2160));
    for (x, y, a) in [
        (0, 0, 255),
        (3839, 2159, 255),
        (3840, 1800, 0),
        (3840, 1799, 255),
        (8139, 1799, 255),
        (8140, 1799, 255),
        (11339, 1799, 255),
        (11339, 2159, 0),
    ] {
        assert_eq!(png.get_pixel(x, y)[3], a, "at {x} × {y}");
    }
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, imv-wayland, grim, wtype and wl-clipboard"]
fn niri_annotate_behind_toolbar() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    let before = lab.image();
    lab.start("snip");
    lab.key("ctrl+a");
    lab.key("d");
    let mut space = lab.command("wtype");
    space.args(["-P", "space", "-s", "1300", "-p", "space"]);
    lab.spawn(space);
    delay(125);
    same(&lab.image(), &before);
    mouse.drag(765, 844, 925, 873);
    let mut child = lab.processes.pop().unwrap();
    assert!(child.0.wait().unwrap().success());
    delay(130);
    let full = lab.image();
    assert_ne!(full.get_pixel(890, 850).0, [255, 74, 91, 255]);
    lab.key("ctrl+c");
    delay(190);
    let out = lab.clipboard();
    assert_eq!(out.get_pixel(890, 850).0, [255, 74, 91, 255]);
    assert_eq!(out.get_pixel(926, 852), before.get_pixel(926, 852));
    lab.app("quit");
}

// Drive an actual, isolated niri with its own HOME, configuration, input,
// and foreground application. Verify both sides of the hot reload.
#[test]
#[ignore = "requires sway, niri, imv-wayland, grim and wtype"]
fn niri_global_hotkeys() {
    let mut lab = Lab::create(true);
    let keyboard = PhysicalKeyboard::new(&lab);
    let dir = lab.root.path().join("config/niri");
    let root = dir.join("config.kdl");
    let backup = dir.join("config.kdl.snappin.bak");
    let keys = dir.join("snappin-hotkeys.kdl");
    fs::write(
        dir.join("binds.kdl"),
        "binds { Print { spawn \"true\"; }; }\n",
    )
    .unwrap();
    let user = format!(
        "{}include \"binds.kdl\"\n",
        fs::read_to_string(&root).unwrap()
    );
    fs::write(&root, &user).unwrap();
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    let baseline = lab.image();
    lab.start("hub");
    mouse.to(70, 70);
    let hub = lab.image();
    mouse.click(931, 257);
    mouse.click(708, 314);
    preview(&lab.image(), "hotkey.png", 342, 155, 756, 590);
    mouse.click(821, 316);
    keyboard.press(99); // already registered by the compositor
    mouse.click(925, 649);
    mouse.to(70, 70);
    let conflict = lab.image();
    preview(&conflict, "hotkey-busy.png", 342, 155, 756, 590);
    assert!(
        imageops::crop_imm(&conflict, 440, 565, 550, 46)
            .to_image()
            .pixels()
            .any(|p| p[0] > 225 && p[1] < 140 && p[2] < 160),
        "the conflict must be visible"
    );
    mouse.click(821, 316);
    keyboard.press(65);
    mouse.click(821, 492);
    keyboard.press(66);
    mouse.click(821, 536);
    lab.key("ctrl+u");
    mouse.click(925, 649);
    mouse.to(70, 70);
    preview(&lab.image(), "hotkey-review.png", 342, 155, 756, 590);
    assert_eq!(fs::read_to_string(&root).unwrap(), user);
    assert!(!backup.exists() && !keys.exists());
    mouse.click(925, 649); // second click at the same point only goes back
    assert!(!backup.exists() && !keys.exists());
    mouse.click(925, 649);
    mouse.click(801, 649);
    delay(450);
    preview(&lab.image(), "hotkey-enabled.png", 342, 155, 756, 590);
    let contents = fs::read_to_string(&keys).unwrap();
    assert!(
        contents.contains("F7 repeat=false")
            && contents.contains("F8 repeat=false")
            && contents.contains("Ctrl+U repeat=false"),
        "{contents}"
    );
    assert_eq!(fs::read_to_string(&backup).unwrap(), user);
    assert!(fs::read_to_string(&root).unwrap().ends_with(&user));
    lab.key("Escape");
    mouse.to(70, 70);
    same(&lab.image(), &baseline);
    keyboard.press(66); // imv, not SnapPin, has focus
    delay(240);
    let opened = lab.image();
    preview(&opened, "hotkey-opened.png", 342, 155, 756, 590);
    // The active F7 and Ctrl+Alt+V replace the two local hints. The
    // remainder of the home panel must be pixel-identical.
    assert_hub(&opened, false);
    let mut rest = opened.clone();
    for x in [458, 745] {
        let before = imageops::crop_imm(&hub, x, 310, 148, 34).to_image();
        assert!(imageops::crop_imm(&opened, x, 310, 148, 34).to_image() != before);
        imageops::replace(&mut rest, &before, i64::from(x), 310);
    }
    same(&rest, &hub);
    lab.key("Escape");
    keyboard.press(65);
    delay(320);
    mouse.drag(120, 180, 450, 360);
    lab.key("ctrl+c");
    same(
        &lab.clipboard(),
        &imageops::crop_imm(&baseline, 120, 180, 330, 180).to_image(),
    );
    let changed = format!(
        "{}// changed outside SnapPin\n",
        fs::read_to_string(&root).unwrap()
    );
    fs::write(&root, &changed).unwrap();
    lab.app("shortcuts");
    mouse.click(821, 492);
    keyboard.press(67);
    mouse.click(925, 649);
    mouse.click(801, 649);
    delay(350);
    assert!(
        fs::read_to_string(&keys)
            .unwrap()
            .contains("F9 repeat=false")
    );
    assert_eq!(fs::read_to_string(&root).unwrap(), changed);
    lab.key("Escape");
    keyboard.press(66);
    same(&lab.image(), &baseline);
    keyboard.press(67);
    delay(250);
    assert_ne!(lab.image(), baseline);
    lab.app("shortcuts");
    mouse.click(695, 649);
    mouse.click(801, 649);
    delay(350);
    assert!(!keys.exists());
    assert_eq!(
        fs::read_to_string(&root).unwrap(),
        format!("{user}// changed outside SnapPin\n")
    );
    assert_eq!(fs::read_to_string(&backup).unwrap(), user);
    lab.key("Escape");
    keyboard.press(67);
    same(&lab.image(), &baseline);
    lab.app("quit");
}

use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as TestKeyboardManager,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as TestKeyboard,
};

delegate_noop!(Driver: TestKeyboardManager);
delegate_noop!(Driver: TestKeyboard);

// Inject evdev keys into the *outer* private Sway. niri gets them as real
// keyboard events through winit, including its global shortcut processing.
// A virtual keyboard directly on niri would bypass compositor bindings.
struct PhysicalKeyboard {
    conn: Connection,
    keyboard: TestKeyboard,
    start: Instant,
}
impl PhysicalKeyboard {
    fn new(lab: &Lab) -> Self {
        use std::os::fd::AsFd;
        use xkbcommon::xkb;
        assert!(lab.niri.is_some());
        let socket = await_path(lab.root.path(), "wayland-", &lab.display);
        let conn = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
        let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
        let qh = queue.handle();
        let seat: WlSeat = globals.bind(&qh, 1..=7, ()).unwrap();
        let manager: TestKeyboardManager = globals.bind(&qh, 1..=1, ()).unwrap();
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        let keymap = xkb::Keymap::new_from_names(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            "",
            "",
            "us",
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap()
        .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(keymap.as_bytes()).unwrap();
        file.write_all(&[0]).unwrap();
        keyboard.keymap(1, file.as_fd(), keymap.len() as u32 + 1);
        keyboard.modifiers(0, 0, 0, 0);
        conn.roundtrip().unwrap();
        delay(160);
        Self {
            conn,
            keyboard,
            start: Instant::now(),
        }
    }
    fn press(&self, code: u32) {
        self.chord(&[code]);
    }
    fn chord(&self, codes: &[u32]) {
        for (&code, down) in codes
            .iter()
            .map(|k| (k, 1))
            .chain(codes.iter().rev().map(|k| (k, 0)))
        {
            self.keyboard
                .key(self.start.elapsed().as_millis() as u32, code, down);
            self.conn.roundtrip().unwrap();
            delay(55);
        }
        delay(120)
    }
}

#[test]
#[ignore = "requires sway, niri, imv-wayland, grim, wl-clipboard and wtype"]
fn niri_global_hotkey_presets() {
    let mut lab = Lab::create(true);
    let keyboard = PhysicalKeyboard::new(&lab);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    lab.pattern();
    let baseline = lab.image();
    // Optionally run this against an unmodified v0.1.0 resident. The
    // settings helper should exit without ending the older session.
    let legacy = std::env::var("SNAPPIN_TEST_LEGACY").ok();
    if let Some(bin) = &legacy {
        assert_eq!(lab.run(bin, &["--version"]), b"SnapPin 0.1.0\n");
        let mut cmd = lab.command(bin);
        cmd.arg("daemon");
        lab.spawn(cmd);
        delay(550);
    }
    let open = |lab: &mut Lab, first| {
        if first || legacy.is_some() {
            lab.start("shortcuts");
        } else {
            lab.app("shortcuts");
        }
    };
    let apply = |lab: &mut Lab| {
        mouse.click(925, 649);
        mouse.click(801, 649);
        delay(400);
        lab.key("Escape");
        delay(170);
        assert_eq!(
            lab.processes
                .last_mut()
                .unwrap()
                .0
                .try_wait()
                .unwrap()
                .is_some(),
            legacy.is_some()
        );
        mouse.to(70, 70);
    };
    open(&mut lab, true);
    mouse.click(489, 649);
    // Record a modifier combination through the outer compositor.
    mouse.click(821, 316);
    keyboard.chord(&[29, 56, 30]); // Ctrl+Alt+A
    apply(&mut lab);
    let keys = lab.root.path().join("config/niri/snappin-hotkeys.kdl");
    assert!(
        fs::read_to_string(&keys)
            .unwrap()
            .contains("Ctrl+Alt+A repeat=false")
    );
    same(&lab.image(), &baseline);
    keyboard.chord(&[29, 56, 30]);
    delay(250);
    mouse.drag(123, 140, 563, 380);
    lab.key("ctrl+c");
    let selection = imageops::crop_imm(&baseline, 123, 140, 440, 240).to_image();
    same(&lab.clipboard(), &selection);
    keyboard.chord(&[29, 56, 47]); // Ctrl+Alt+V
    delay(200);
    mouse.to(70, 70);
    let pinned = lab.image();
    same(
        &imageops::crop_imm(&pinned, 500, 330, 440, 240).to_image(),
        &selection,
    );
    open(&mut lab, false);
    mouse.click(600, 649); // F1/F3
    apply(&mut lab);
    assert!(
        fs::read_to_string(&keys)
            .unwrap()
            .contains("F1 repeat=false")
    );
    same(&lab.image(), &pinned);
    keyboard.chord(&[42, 61]); // Shift+F3, hide the existing pin
    same(&lab.image(), &baseline);
    keyboard.press(59); // F1
    delay(240);
    mouse.drag(620, 328, 950, 508);
    lab.key("ctrl+c");
    let second = imageops::crop_imm(&baseline, 620, 328, 330, 180).to_image();
    same(&lab.clipboard(), &second);
    keyboard.press(61); // F3
    mouse.to(70, 70);
    delay(150);
    same(
        &imageops::crop_imm(&lab.image(), 577, 382, 330, 180).to_image(),
        &second,
    );
    lab.app("quit");
}

// Parseable KDL is not necessarily a valid niri configuration. Test the
// validation boundary, then introduce a conflict between review and apply.
#[test]
#[ignore = "requires headless sway, niri, grim and wtype"]
fn niri_global_hotkey_validation() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    let dir = lab.root.path().join("custom config");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("example.kdl");
    let invalid = "nonexistent-snappin-option true\n";
    fs::write(&path, invalid).unwrap();
    let mut cmd = lab.command(EXE);
    cmd.arg("shortcuts").env("NIRI_CONFIG", &path);
    lab.spawn(cmd);
    delay(500);
    let rejected = |expected: &str| {
        mouse.click(801, 649);
        delay(280);
        let image = lab.image();
        assert!(
            imageops::crop_imm(&image, 440, 565, 550, 46)
                .to_image()
                .pixels()
                .any(|p| p[0] > 225 && p[1] < 140 && p[2] < 160)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    };
    mouse.click(925, 649);
    rejected(invalid);
    fs::write(&path, "// valid\n").unwrap();
    mouse.click(890, 257); // recheck
    mouse.click(925, 649);
    let conflict = "binds { Alt+Ctrl+A { spawn \"true\"; }; }\n";
    fs::write(&path, conflict).unwrap();
    rejected(conflict);
    assert!(
        !lab.root
            .path()
            .join("config/niri/snappin-hotkeys.kdl")
            .exists()
    );
    lab.app("quit");
}

// The visible center and both main actions must be in their intended
// locations at the same scale as the hit regions, even on a 480x360 output.
fn assert_hub(frame: &RgbaImage, light: bool) {
    let w = frame.width() as f32;
    let h = frame.height() as f32;
    let scale = (w / 632.).min(h / 488.).min(1.);
    let value = |x: f32, y: f32| {
        let px = (w * 0.5 + (x - 304.) * scale).round() as u32;
        let py = (h * 0.5 + (y - 232.) * scale).round() as u32;
        let [r, g, b, _] = frame.get_pixel(px, py).0;
        assert_eq!([r, g], [g, b], "non-neutral surface at {px}, {py}");
        r as i16
    };
    let panel = value(300., 38.);
    assert!(if light { panel > 240 } else { panel < 40 });
    // Verify both action labels and glyphs against their local background.
    for x in [24., 311.] {
        let bg = value(x + 106., 120.);
        let contrast = |start: i32, end: i32| {
            (start..end)
                .flat_map(|dx| (124..170).map(move |y| (dx, y)))
                .filter(|&(dx, y)| (value(x + dx as f32, y as f32) - bg).abs() > 80)
                .count()
        };
        assert!(contrast(20, 116) > 130, "missing action title at {x}");
        assert!(contrast(155, 255) > 75, "missing action icon at {x}");
    }
}

#[test]
#[ignore = "requires headless sway, niri, imv-wayland, grim, rsvg-convert, wtype and wl-clipboard"]
fn niri_home_shortcuts_after_restart() {
    let mut lab = Lab::create(true);
    let keyboard = PhysicalKeyboard::new(&lab);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    landscape(&mut lab);
    mouse.to(90, 70);
    let landscape = lab.image();
    lab.start("hub");
    let local = lab.image();
    lab.app("shortcuts");
    mouse.click(821, 316);
    keyboard.chord(&[125, 42, 31]); // Super+Shift+S
    mouse.click(821, 360);
    keyboard.press(61); // F3
    mouse.click(925, 649);
    mouse.click(801, 649);
    delay(400);
    let path = lab.root.path().join("config/niri/snappin-hotkeys.kdl");
    let keys = fs::read_to_string(&path).unwrap();
    assert!(keys.contains("Super+Shift+S repeat=false") && keys.contains("F3 repeat=false"));
    lab.app("quit");
    mouse.to(90, 70);
    lab.start("hub");
    let mut saved = lab.image();
    assert_hub(&saved, false);
    preview(&saved, "control-custom.png", 342, 155, 756, 590);
    // The only visual change on a cold start is the longer first keycap.
    let old = imageops::crop_imm(&local, 458, 310, 148, 34).to_image();
    assert!(imageops::crop_imm(&saved, 458, 310, 148, 34).to_image() != old);
    imageops::replace(&mut saved, &old, 458, 310);
    same(&saved, &local);
    mouse.click(848, 257);
    mouse.to(90, 70);
    let light = lab.image();
    assert_hub(&light, true);
    preview(&light, "control-custom-light.png", 342, 155, 756, 590);
    assert_eq!(fs::read_to_string(&path).unwrap(), keys);
    lab.key("Escape");
    keyboard.chord(&[125, 42, 31]);
    delay(270);
    mouse.drag(140, 105, 500, 305);
    lab.key("ctrl+c");
    let selection = imageops::crop_imm(&landscape, 140, 105, 360, 200).to_image();
    same(&lab.clipboard(), &selection);
    keyboard.press(61);
    delay(200);
    mouse.to(90, 70);
    same(
        &imageops::crop_imm(&lab.image(), 540, 350, 360, 200).to_image(),
        &selection,
    );
    lab.app("quit");
}

#[test]
#[ignore = "requires headless sway, niri, imv-wayland, grim, wtype and rsvg-convert"]
fn niri_monochrome_themes() {
    let mut lab = Lab::create(true);
    let mouse = Mouse::new(&lab.display, 1440, 900);
    landscape(&mut lab);
    lab.start("hub");
    let panel = |name: &str| {
        mouse.to(90, 70);
        let frame = lab.image();
        preview(&frame, name, 342, 155, 756, 590);
        for (_, _, p) in imageops::crop_imm(&frame, 421, 236, 598, 428)
            .to_image()
            .enumerate_pixels()
        {
            let [r, g, b, _] = p.0;
            assert!(
                r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1,
                "unexpected hue in {name}, {p:?}"
            );
        }
        frame
    };
    assert_hub(&panel("control-dark.png"), false);
    mouse.to(575, 361);
    preview(&lab.image(), "hover.png", 342, 155, 756, 590);
    mouse.click(931, 257);
    panel("settings.png");
    mouse.click(786, 361);
    panel("preferences-zh.png");
    mouse.click(920, 361);
    panel("preferences-en.png");
    mouse.click(650, 361);
    lab.app("hub");
    mouse.click(848, 257);
    assert_hub(&panel("control-light.png"), true);
    mouse.click(931, 257);
    panel("settings-light.png");
    mouse.click(708, 314);
    panel("global-shortcuts-light.png");
    lab.app("hub");
    mouse.click(891, 257);
    panel("help-light.png");
    lab.app("snip");
    delay(290);
    mouse.to(647, 300);
    preview(&lab.image(), "hint-en.png", 440, 795, 560, 105);
    preview(&lab.image(), "magnifier-light.png", 455, 180, 490, 346);
    mouse.drag(210, 151, 1230, 671);
    mouse.to(1350, 100);
    preview(&lab.image(), "capture-light.png", 82, 70, 1276, 765);
    lab.key("ctrl+t");
    mouse.to(640, 350);
    mouse.button(1, ButtonState::Pressed);
    mouse.button(1, ButtonState::Released);
    mouse.to(525, 250);
    delay(100);
    preview(&lab.image(), "menu-light.png", 570, 295, 400, 550);
    lab.key("Escape");
    lab.app("quit");
}
