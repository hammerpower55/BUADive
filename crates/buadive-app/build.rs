use std::path::PathBuf;

fn main() {
    let source = "../../assets/logo.png";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-env-changed=BUADIVE_EMBED_SPEECH_WHL");
    println!("cargo:rustc-check-cfg=cfg(buadive_embedded_speech_arm64)");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source).unwrap().thumbnail(256, 256).into_rgba8();
    std::fs::write(out.join("logo.rgba"), logo.as_raw()).unwrap();

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_os == "windows" && target_arch == "aarch64" {
        if let Ok(whl) = std::env::var("BUADIVE_EMBED_SPEECH_WHL") {
            let trimmed = whl.trim();
            if !trimmed.is_empty() {
                let whl_path = PathBuf::from(trimmed);
                assert!(
                    whl_path.is_file(),
                    "BUADIVE_EMBED_SPEECH_WHL does not exist: {}",
                    whl_path.display()
                );
                println!("cargo:rerun-if-changed={}", whl_path.display());
                std::fs::copy(&whl_path, out.join("embedded_speech_arm64.whl"))
                    .expect("failed to stage BUADIVE_EMBED_SPEECH_WHL into OUT_DIR");
                println!("cargo:rustc-cfg=buadive_embedded_speech_arm64");
            }
        }
    }

    #[cfg(windows)]
    windows_resources(&logo, &out);
}

#[cfg(windows)]
fn windows_resources(logo: &image::RgbaImage, out: &std::path::Path) {
    let ico = out.join("buadive.ico");
    logo.save(&ico).unwrap();
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap())
        .set("ProductName", "BUA Dive")
        .set("FileDescription", "BUA Dive");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
        res.set("FileDescription", "BUA Dive (Windows ARM64)");
    }
    res.compile().unwrap();
}
