fn main() {
    slint_build::compile("ui/app.slint").expect("failed to compile Slint UI");
    // Host is Linux; still embed the dark ICO when the target is Windows.
    if std::env::var("CARGO_CFG_TARGET_OS").ok().as_deref() == Some("windows") {
        let mut res = winres::WindowsResource::new();
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
        let ico = std::path::Path::new(&manifest_dir).join("packaging/dp-mark-dark.ico");
        res.set_windres_path("x86_64-w64-mingw32-windres");
        res.set_ar_path("x86_64-w64-mingw32-ar");
        res.set_icon(ico.to_str().unwrap());
        res.set("FileDescription", "DP Days Counter");
        res.set("ProductName", "DP Days Counter");
        res.set("ProductVersion", "2.1.1");
        res.set("FileVersion", "2.1.1");
        res.set("CompanyName", "DeLion Software");
        res.set("LegalCopyright", "MIT");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winres: {err}");
        }
    }
}
