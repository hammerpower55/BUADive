//! Per-user folders. Windows uses its environment variables, macOS uses `~/Library`.
use std::path::PathBuf;

/// Named in the instructions sent to models.
pub const OS: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "linux") {
    "Linux"
} else {
    "macOS"
};
pub const TRANSCRIBE_LIB: &str = if cfg!(windows) {
    "transcribe.dll"
} else if cfg!(target_os = "linux") {
    "libtranscribe.so"
} else {
    "libtranscribe.dylib"
};
pub const ONNX_LIB: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "linux") {
    "libonnxruntime.so"
} else {
    "libonnxruntime.dylib"
};

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn app_support() -> Option<PathBuf> {
    home_dir().map(|h| h.join("Library").join("Application Support"))
}

#[cfg(target_os = "linux")]
fn xdg(var: &str, fallback: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home_dir().map(|p| p.join(fallback)))
}

/// Parent of the settings folder. Settings can hold API keys, so temp is only a last resort.
pub fn config_root() -> PathBuf {
    #[cfg(windows)]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root = app_support();
    #[cfg(target_os = "linux")]
    let root = xdg("XDG_CONFIG_HOME", ".config");
    root.unwrap_or_else(std::env::temp_dir)
}

/// Parent of large local files such as speech models.
pub fn local_data_root() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    return app_support();
    #[cfg(target_os = "linux")]
    return xdg("XDG_DATA_HOME", ".local/share");
}

/// Returns true if `path` is a regular file and, on Windows, its PE machine header matches the
/// running process architecture (`0xAA64` for ARM64, `0x8664` for x64). Prevents an ARM64 build
/// from attempting to load stale or third-party x64 DLLs (which fails with ERROR_BAD_EXE_FORMAT).
pub fn library_matches_current_arch(path: &std::path::Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        pe_machine(path).is_some_and(|machine| machine == expected_pe_machine())
    }
    #[cfg(not(windows))]
    {
        true
    }
}

#[cfg(any(windows, test))]
fn pe_machine(path: &std::path::Path) -> Option<u16> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let mut dos = [0u8; 64];
    file.read_exact(&mut dos).ok()?;
    if &dos[0..2] != b"MZ" {
        return None;
    }
    let pe_offset = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]) as u64;
    file.seek(SeekFrom::Start(pe_offset)).ok()?;
    let mut pe_hdr = [0u8; 6];
    file.read_exact(&mut pe_hdr).ok()?;
    if &pe_hdr[0..4] != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes([pe_hdr[4], pe_hdr[5]]))
}

#[cfg(windows)]
const fn expected_pe_machine() -> u16 {
    #[cfg(target_arch = "aarch64")]
    {
        0xAA64 // IMAGE_FILE_MACHINE_ARM64
    }
    #[cfg(target_arch = "x86_64")]
    {
        0x8664 // IMAGE_FILE_MACHINE_AMD64
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        0x014C // IMAGE_FILE_MACHINE_I386
    }
}

#[cfg(test)]
#[test]
fn pe_machine_parses_arm64_and_x64_headers() {
    let dir = std::env::temp_dir().join(format!("buadive-pe-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let make_pe = |name: &str, machine: u16| {
        let mut buf = vec![0u8; 0x90];
        buf[0] = b'M';
        buf[1] = b'Z';
        buf[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        buf[0x80..0x84].copy_from_slice(b"PE\0\0");
        buf[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        let p = dir.join(name);
        std::fs::write(&p, buf).unwrap();
        p
    };
    let arm64 = make_pe("arm64.dll", 0xAA64);
    let x64 = make_pe("x64.dll", 0x8664);
    let bad = dir.join("bad.dll");
    std::fs::write(&bad, b"not-a-pe").unwrap();

    assert_eq!(pe_machine(&arm64), Some(0xAA64));
    assert_eq!(pe_machine(&x64), Some(0x8664));
    assert_eq!(pe_machine(&bad), None);
    #[cfg(all(windows, target_arch = "aarch64"))]
    {
        assert!(library_matches_current_arch(&arm64));
        assert!(!library_matches_current_arch(&x64));
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        assert!(library_matches_current_arch(&x64));
        assert!(!library_matches_current_arch(&arm64));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn settings_live_in_application_support_not_temp() {
    let home = home_dir().expect("HOME");
    let path = crate::AppConfig::config_path();
    assert!(path.starts_with(home.join("Library/Application Support/BUADive-Computer")));
    assert!(!path.starts_with(std::env::temp_dir()));
    assert_eq!(
        local_data_root(),
        Some(home.join("Library/Application Support"))
    );
}
