use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[derive(Deserialize)]
struct Ocr {
    text: String,
}

pub fn read_primary_screen() -> Result<String, String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("screen.ps1"),
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Windows OCR failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let result: Ocr = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(result.text.chars().take(12000).collect())
}
