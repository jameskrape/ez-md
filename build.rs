// Embeds the app icon in the Windows executable (R-F30): only when building for Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/logo/ez-md.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo/ez-md.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
