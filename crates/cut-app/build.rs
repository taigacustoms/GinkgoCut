//! The icon of the Windows program and the data that Explorer shows in its
//! properties (the version comes from Cargo.toml). As the build script of
//! ShokujoDX.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=../../data/icon/app.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../data/icon/app.ico")
        .set("FileDescription", "GinkgoCut")
        .set("ProductName", "GinkgoCut")
        .set("OriginalFilename", "GinkgoCut.exe")
        .set("LegalCopyright", "GPL-3.0-or-later");
    // A computer with no Windows SDK still builds the program, with no icon.
    if let Err(e) = res.compile() {
        println!("cargo:warning=The program has no icon: {e}");
    }
}
