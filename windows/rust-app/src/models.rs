use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::{path::Path, process::Command};

#[derive(Deserialize)]
struct UpdateResult {
    updates: Vec<String>,
}

pub fn check(root: &Path, download: bool) -> Result<Vec<String>, String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("models.ps1"),
        ])
        .env("NEEDLEDIVE_DATA", root)
        .env(
            "NEEDLEDIVE_UPDATE_MODE",
            if download { "download" } else { "check" },
        )
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Model check failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let result: UpdateResult = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(result.updates)
}

/// Downloads the TinyASR English speech pack (en/es/it/pt) and Silero VAD
/// into `<root>/models/tinyasr`, skipping files that already exist.
pub fn download_tinyasr(root: &Path) -> Result<String, String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("tinyasr.ps1"),
        ])
        .env("NEEDLEDIVE_DATA", root)
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Could not start TinyASR model download: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "TinyASR model download failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
