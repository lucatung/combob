//! Build script: embeds `assets/logo.ico` into the executable's resources on Windows, so Explorer
//! and shortcuts show the app icon. The window icon is set at runtime in `gui::logo`.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_TARGET_OS").as_deref() == Some(std::ffi::OsStr::new("windows")) {
        println!("cargo:rerun-if-changed=assets/logo.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/logo.ico")
            .set("ProductName", "ComboSight")
            .set("FileDescription", "ComboSight")
            .compile()
            .expect("failed to embed the Windows executable icon");
    }
}
