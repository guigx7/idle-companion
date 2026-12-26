//! Registers this binary as a native messaging host for Chromium browsers, per user.

use std::io;
use std::path::{Path, PathBuf};

pub const HOST_NAME: &str = "app.idlecompanion.host";
/// Pinned by the `key` in the extension manifest.
pub const EXTENSION_ID: &str = "acephhfbaffeomcopenjkbobohngkjam";

fn manifest(executable: &Path) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "name": HOST_NAME,
        "description": "Idle Companion bridge",
        "path": executable,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    }))
    .unwrap_or_default()
}

#[cfg(not(windows))]
fn browser_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return vec![];
    };
    let (base, names) = if cfg!(target_os = "macos") {
        (
            home.join("Library/Application Support"),
            [
                "Google/Chrome",
                "Chromium",
                "Microsoft Edge",
                "BraveSoftware/Brave-Browser",
            ],
        )
    } else {
        (
            home.join(".config"),
            [
                "google-chrome",
                "chromium",
                "microsoft-edge",
                "BraveSoftware/Brave-Browser",
            ],
        )
    };
    // Only browsers that exist: never create a profile folder for a missing one.
    names
        .iter()
        .map(|name| base.join(name))
        .filter(|dir| dir.is_dir())
        .map(|dir| dir.join("NativeMessagingHosts"))
        .collect()
}

#[cfg(not(windows))]
pub fn install() -> io::Result<Vec<PathBuf>> {
    let executable = std::env::current_exe()?.canonicalize()?;
    let mut written = vec![];
    for dir in browser_dirs() {
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(format!("{HOST_NAME}.json"));
        std::fs::write(&file, manifest(&executable))?;
        written.push(file);
    }
    Ok(written)
}

#[cfg(not(windows))]
pub fn uninstall() -> io::Result<()> {
    for dir in browser_dirs() {
        match std::fs::remove_file(dir.join(format!("{HOST_NAME}.json"))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(windows)]
const REGISTRY: [&str; 4] = [
    r"HKCU\Software\Google\Chrome\NativeMessagingHosts",
    r"HKCU\Software\Chromium\NativeMessagingHosts",
    r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts",
    r"HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
];

#[cfg(windows)]
fn reg(args: &[&str]) -> io::Result<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Ok(std::process::Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .status()?
        .success())
}

#[cfg(windows)]
pub fn install() -> io::Result<Vec<PathBuf>> {
    let executable = std::env::current_exe()?;
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))?
        .join("idle-companion");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{HOST_NAME}.json"));
    std::fs::write(&file, manifest(&executable))?;
    for root in REGISTRY {
        let key = format!(r"{root}\{HOST_NAME}");
        if !reg(&[
            "add",
            &key,
            "/ve",
            "/t",
            "REG_SZ",
            "/d",
            &file.to_string_lossy(),
            "/f",
        ])? {
            return Err(io::Error::other(format!("could not write {key}")));
        }
    }
    Ok(vec![file])
}

#[cfg(windows)]
pub fn uninstall() -> io::Result<()> {
    for root in REGISTRY {
        reg(&["delete", &format!(r"{root}\{HOST_NAME}"), "/f"])?;
    }
    Ok(())
}

pub fn is_allowed_origin(origin: &str) -> bool {
    origin.trim_end_matches('/') == format!("chrome-extension://{EXTENSION_ID}")
}
