//! Embeds the app icon and version information in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/icon.ico")
            .set("ProductName", "PDF2MD")
            .set("FileDescription", "PDF2MD - convert PDF to Markdown");
        if let Err(err) = res.compile() {
            println!("cargo:warning=could not embed the icon: {err}");
        }
    }
}
