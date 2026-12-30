mod app;
mod desktop;
mod editor;
mod fonts;
mod ipc;
mod markup;
mod picture;
mod pins;
mod platform;
mod shortcuts;
mod storage;
mod ui;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => println!("{}", ipc::HELP),
        Some("-V" | "--version") => println!("SnapPin {}", env!("CARGO_PKG_VERSION")),
        Some("doctor") => platform::doctor()?,
        Some("shortcuts-check") => platform::check_shortcuts(&args[1..])?,
        _ => platform::run(ipc::parse(&args)?)?,
    }
    Ok(())
}
