//! The icon of the Windows program (the floor icon: the leaf in charcoal on
//! a gold tile) and the data that Explorer shows in its properties.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=../../data/icon/floor.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../data/icon/floor.ico")
        .set("FileDescription", "GinkgoCutFL")
        .set("ProductName", "GinkgoCutFL")
        .set("OriginalFilename", "GinkgoCutFL.exe")
        .set("LegalCopyright", "GPL-3.0-or-later");
    if let Err(e) = res.compile() {
        println!("cargo:warning=The program has no icon: {e}");
    }
}
