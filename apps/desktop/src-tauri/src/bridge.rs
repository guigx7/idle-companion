//! Browser bridge management: registers the native host and hands the extension to the player.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    /// Browsers found on this computer.
    pub browsers: Vec<String>,
    /// Browsers whose registration points to this installation.
    pub installed: Vec<String>,
}

/// The host is shipped next to the main executable, in development and in bundles.
fn host() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = exe.with_file_name(format!(
        "idle-companion-host{}",
        std::env::consts::EXE_SUFFIX
    ));
    if file.is_file() {
        Ok(file)
    } else {
        Err("A ponte não veio com esta instalação. Reinstale o Idle Companion.".into())
    }
}

fn run(argument: &str) -> Result<String, String> {
    let mut command = Command::new(host()?);
    command.arg(argument);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err("Não foi possível registrar a ponte. Confira se há um navegador Chromium instalado (Chrome, Edge ou Brave).".into())
    }
}

pub fn status() -> Result<BridgeStatus, String> {
    serde_json::from_str(&run("--status")?).map_err(|e| e.to_string())
}

pub fn install() -> Result<BridgeStatus, String> {
    run("--install")?;
    status()
}

pub fn uninstall() -> Result<BridgeStatus, String> {
    run("--uninstall")?;
    status()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn extension_folder() -> Option<PathBuf> {
    Some(idle_storage::default_database_path()?.with_file_name("extension"))
}

/// Keeps the folder the player already loaded in the browser in step with this version of the app.
pub fn refresh_extension(app: &AppHandle) {
    if extension_folder().is_some_and(|folder| folder.is_dir()) {
        let _ = export_extension(app);
    }
}

/// Browsers cannot pick a folder inside an app bundle, so the extension is copied next to the data.
pub fn export_extension(app: &AppHandle) -> Result<PathBuf, String> {
    let mut source = app
        .path()
        .resource_dir()
        .map_err(|e| e.to_string())?
        .join("extension");
    if cfg!(debug_assertions) && !source.is_dir() {
        source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../browser-extension/dist");
    }
    let target = extension_folder().ok_or("Pasta de dados não encontrada.")?;
    copy_dir(&source, &target)
        .map_err(|_| "Não foi possível copiar a extensão para a pasta de dados.".to_owned())?;
    Ok(target)
}
