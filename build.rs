fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=QuickIP.ico");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        // Embed QuickIP.ico and UAC administrator manifest when building on Windows or with windres available.
        let mut res = winres::WindowsResource::new();
        res.set_icon("QuickIP.ico");
        res.set_manifest_file("app.manifest");
        res.set("ProductName", "QuickIP");
        res.set("FileDescription", "QuickIP v2.2.1 - Windows 11 WinUI 3 极速网络配置与现场诊断工具");
        res.set("FileVersion", "2.2.1.0");
        res.set("ProductVersion", "2.2.1.0");

        if let Err(err) = res.compile() {
            println!("cargo:warning=Skipping Windows resource embedding (windres/rc unavailable): {err}");
        }
    }
}
