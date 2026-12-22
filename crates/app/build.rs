//! Windows only: embed the icon (resource id 1, which GPUI windows load) and a version block into
//! `upstroke.exe`. Runs on the host, so the target OS comes from a Cargo variable.
//! Copied from duchuynguyen93/assay build.rs (MIT).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/upstroke.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/icon/upstroke.ico", "1");
        res.set("ProductName", "Upstroke");
        res.set("FileDescription", "Upstroke");
        res.set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            println!("cargo:warning=cannot embed Windows resources: {e}");
            // A Windows build without its icon must not pass; a cross check from elsewhere may.
            if cfg!(windows) {
                std::process::exit(1);
            }
        }
    }
}
