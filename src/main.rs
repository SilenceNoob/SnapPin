#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod autostart;
mod desktop;
mod editor;
mod fonts;
mod i18n;
mod ipc;
mod markup;
mod picture;
mod pins;
#[cfg(target_os = "linux")]
mod platform;
#[cfg(any(windows, target_os = "macos"))]
#[path = "native/mod.rs"]
mod platform;
#[cfg(any(windows, target_os = "macos", test))]
mod raster;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
compile_error!("SnapPin supports Windows, macOS and Linux/Wayland");
mod shortcuts;
mod storage;
mod ui;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    platform::attach_console();
    if let Err(err) = run() {
        eprintln!("SnapPin · {err:#}");
        #[cfg(any(windows, target_os = "macos"))]
        if std::env::args_os().len() == 1 {
            rfd::MessageDialog::new()
                .set_title("SnapPin")
                .set_description(format!("{err:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn run() -> anyhow::Result<()> {
    let config = storage::Settings::load();
    config
        .as_ref()
        .map(|s| s.language)
        .unwrap_or_default()
        .activate();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => println!("{}", i18n::tr::help()),
        Some("-V" | "--version") => println!("SnapPin {}", env!("CARGO_PKG_VERSION")),
        Some("doctor") => platform::doctor()?,
        Some("shortcuts-check") => platform::check_shortcuts(&args[1..])?,
        _ => platform::run(ipc::parse(&args)?, config)?,
    }
    Ok(())
}
