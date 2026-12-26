//! The icon and the name of the program for Windows, and the name for macOS when it runs
//! outside of the application bundle (`cargo run`); the bundle has its own `Info.plist`.

fn main() {
    println!("cargo:rerun-if-changed=tools/icon.ico");
    println!("cargo:rerun-if-changed=tools/unbundled.plist");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // without it the menu bar shows the name of the file, "hradlo"
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
        println!(
            "cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{folder}/tools/unbundled.plist"
        );
    }
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        // the first icon of the program, `src/window.rs` uses it too
        r.set_icon_with_id("tools/icon.ico", "1");
        r.set("ProductName", "Hradlo")
            .set("FileDescription", "Hradlo");
        r.compile().expect("the resources of the program");
    }
}
