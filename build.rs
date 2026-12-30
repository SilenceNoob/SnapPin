fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/snappin.ico");
        println!("cargo:rerun-if-changed=assets/windows.manifest");
        winresource::WindowsResource::new()
            .set("ProductName", "SnapPin")
            .set("FileDescription", "SnapPin")
            .set("OriginalFilename", "snappin.exe")
            .set_icon("assets/snappin.ico")
            .set_manifest_file("assets/windows.manifest")
            .compile()
            .expect("Windows resource compiler (Windows SDK or MinGW windres)");
    }
}
