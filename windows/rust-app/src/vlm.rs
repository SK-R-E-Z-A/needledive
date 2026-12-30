use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VlmPreset {
    #[default]
    Off,
    SmolVlm2,
    Qwen25Vl3b,
    Custom,
}

impl VlmPreset {
    pub const ALL: [Self; 4] = [Self::Off, Self::SmolVlm2, Self::Qwen25Vl3b, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off (UI Automation + OCR only)",
            Self::SmolVlm2 => "SmolVLM-2.2B 4-bit (~1.1 GB)",
            Self::Qwen25Vl3b => "Qwen2.5-VL-3B-Instruct Q4_K_M (~1.93 GB)",
            Self::Custom => "Custom local model path",
        }
    }

    pub fn default_filename(self) -> Option<&'static str> {
        match self {
            Self::SmolVlm2 => Some("SmolVLM2-2.2B-Instruct-Q4_K_M.gguf"),
            Self::Qwen25Vl3b => Some("Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf"),
            Self::Off | Self::Custom => None,
        }
    }

    pub fn default_mmproj_filename(self) -> Option<&'static str> {
        match self {
            Self::Qwen25Vl3b => Some("mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf"),
            Self::SmolVlm2 => Some("mmproj-SmolVLM2-2.2B-Instruct-Q8_0.gguf"),
            Self::Off | Self::Custom => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VlmConfig {
    pub preset: VlmPreset,
    pub model_path: String,
    pub mmproj_path: String,
    pub runner_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VlmStatus {
    pub enabled: bool,
    pub ready: bool,
    pub resolved_model: Option<PathBuf>,
    pub resolved_mmproj: Option<PathBuf>,
    pub resolved_runner: Option<PathBuf>,
    pub summary: String,
}

fn find_in_search_roots(root: &Path, filename: &str) -> Option<PathBuf> {
    let candidates = [
        root.join("models").join(filename),
        root.join(filename),
        Path::new(env!("CARGO_MANIFEST_DIR")).join(filename),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(filename),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_runner(root: &Path, configured: &str) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        return p.is_file().then_some(p);
    }
    for name in ["llama-mtmd-cli.exe", "llama-cli.exe"] {
        if let Some(p) = find_in_search_roots(root, name) {
            return Some(p);
        }
        let runtime = root.join("runtime").join(name);
        if runtime.is_file() {
            return Some(runtime);
        }
    }
    None
}

pub fn inspect(root: &Path, config: &VlmConfig) -> VlmStatus {
    if config.preset == VlmPreset::Off {
        return VlmStatus {
            enabled: false,
            ready: false,
            resolved_model: None,
            resolved_mmproj: None,
            resolved_runner: None,
            summary: "Optional VLM is off. Using Windows UI Automation + OCR.".into(),
        };
    }

    let resolved_model = {
        let trimmed = config.model_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            p.is_file().then_some(p)
        } else {
            config
                .preset
                .default_filename()
                .and_then(|name| find_in_search_roots(root, name))
        }
    };

    let Some(model) = resolved_model else {
        let hint = config
            .preset
            .default_filename()
            .map(|n| format!("Place {n} in data/models/ or set a custom model path."))
            .unwrap_or_else(|| "Set a local model path in Settings.".into());
        return VlmStatus {
            enabled: true,
            ready: false,
            resolved_model: None,
            resolved_mmproj: None,
            resolved_runner: None,
            summary: format!("Model file not found. {hint}"),
        };
    };

    let size_gb = std::fs::metadata(&model)
        .map(|m| m.len() as f64 / (1024.0 * 1024.0 * 1024.0))
        .unwrap_or(0.0);

    let is_gguf = model
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"));

    let resolved_mmproj = if !config.mmproj_path.trim().is_empty() {
        let p = PathBuf::from(config.mmproj_path.trim());
        p.is_file().then_some(p)
    } else {
        config
            .preset
            .default_mmproj_filename()
            .and_then(|name| find_in_search_roots(root, name))
            .or_else(|| {
                if config.preset == VlmPreset::Qwen25Vl3b {
                    find_in_search_roots(root, "mmproj-Qwen2.5-VL-3B-Instruct-f16.gguf")
                } else {
                    None
                }
            })
    };

    let resolved_runner = resolve_runner(root, &config.runner_path);

    if is_gguf {
        let mut missing = Vec::new();
        if resolved_mmproj.is_none() {
            missing.push("mmproj-*.gguf vision projector");
        }
        if resolved_runner.is_none() {
            missing.push("llama-mtmd-cli.exe runner");
        }
        if !missing.is_empty() {
            return VlmStatus {
                enabled: true,
                ready: false,
                resolved_model: Some(model.clone()),
                resolved_mmproj,
                resolved_runner,
                summary: format!(
                    "Found {} ({:.2} GiB). Missing: {}.",
                    model.file_name().unwrap_or_default().to_string_lossy(),
                    size_gb,
                    missing.join(" and ")
                ),
            };
        }
    }

    VlmStatus {
        enabled: true,
        ready: resolved_runner.is_some(),
        resolved_model: Some(model.clone()),
        resolved_mmproj,
        resolved_runner,
        summary: format!(
            "Ready: {} ({:.2} GiB).",
            model.file_name().unwrap_or_default().to_string_lossy(),
            size_gb
        ),
    }
}

fn capture_screen_png(path: &Path) -> Result<(), String> {
    let script = format!(
        r#"Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $bmp.Save('{}',[System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()"#,
        path.display().to_string().replace('\'', "''")
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Screen capture failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// Downloads the optional default Qwen2.5-VL-3B-Instruct bundle (skipping files already present):
/// main GGUF model, matching Q8_0 mmproj projector, and latest llama.cpp Windows CPU runner.
pub fn download_bundle(root: &Path, preset: VlmPreset) -> Result<String, String> {
    if preset != VlmPreset::Qwen25Vl3b {
        return Err("In-app download currently supports the default Qwen2.5-VL-3B-Instruct preset.".into());
    }
    let models_dir = root.join("models");
    let runtime_dir = root.join("runtime");
    std::fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&runtime_dir).map_err(|e| e.to_string())?;

    let existing_model = find_in_search_roots(root, "Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf");
    let existing_mmproj = find_in_search_roots(root, "mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf");
    let existing_runner = resolve_runner(root, "");

    let script = r#"
$ErrorActionPreference = 'Stop'
$modelsDir = $env:NEEDLEDIVE_VLM_MODELS
$runtimeDir = $env:NEEDLEDIVE_VLM_RUNTIME

if ($env:NEEDLEDIVE_NEED_MODEL -eq '1') {
    $out = Join-Path $modelsDir 'Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf'
    curl.exe -L --fail --retry 3 -o $out 'https://huggingface.co/ggml-org/Qwen2.5-VL-3B-Instruct-GGUF/resolve/main/Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf'
}
if ($env:NEEDLEDIVE_NEED_MMPROJ -eq '1') {
    $out = Join-Path $modelsDir 'mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf'
    curl.exe -L --fail --retry 3 -o $out 'https://huggingface.co/ggml-org/Qwen2.5-VL-3B-Instruct-GGUF/resolve/main/mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf'
}
if ($env:NEEDLEDIVE_NEED_RUNNER -eq '1') {
    $rels = Invoke-RestMethod -Uri 'https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10' -Headers @{'User-Agent'='needledive'}
    $asset = $null
    foreach ($r in $rels) {
        $hit = $r.assets | Where-Object { $_.name -match 'win-cpu-x64\.zip$' } | Select-Object -First 1
        if ($hit) { $asset = $hit; break }
    }
    if (-not $asset) { throw 'Could not find Windows llama.cpp release archive.' }
    $zip = Join-Path $env:TEMP $asset.name
    $tmp = Join-Path $env:TEMP 'needledive-llama-setup'
    curl.exe -L --fail --retry 3 -o $zip $asset.browser_download_url
    if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    Get-ChildItem -Path $tmp -Recurse -File | Where-Object { $_.Extension -in '.exe', '.dll' } | ForEach-Object {
        Copy-Item $_.FullName -Destination (Join-Path $runtimeDir $_.Name) -Force
    }
    Remove-Item -Force $zip
    Remove-Item -Recurse -Force $tmp
}
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("NEEDLEDIVE_VLM_MODELS", &models_dir)
        .env("NEEDLEDIVE_VLM_RUNTIME", &runtime_dir)
        .env(
            "NEEDLEDIVE_NEED_MODEL",
            if existing_model.is_some() { "0" } else { "1" },
        )
        .env(
            "NEEDLEDIVE_NEED_MMPROJ",
            if existing_mmproj.is_some() { "0" } else { "1" },
        )
        .env(
            "NEEDLEDIVE_NEED_RUNNER",
            if existing_runner.is_some() { "0" } else { "1" },
        )
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "VLM download failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok("Optional VLM bundle is ready.".into())
}

/// Optional visual screen description hook.
/// Kept behind one function so future phone-to-PC subscription quotas can gate remote calls cleanly.
pub fn describe_screen(root: &Path, config: &VlmConfig, prompt: &str) -> Result<String, String> {
    let status = inspect(root, config);
    if !status.enabled {
        return Err(status.summary);
    }
    if !status.ready {
        return Err(status.summary);
    }
    let model = status
        .resolved_model
        .ok_or_else(|| "VLM model path missing.".to_string())?;
    let runner = status
        .resolved_runner
        .ok_or_else(|| "VLM runner path missing.".to_string())?;
    let png = tempfile::Builder::new()
        .suffix(".png")
        .tempfile()
        .map_err(|e| e.to_string())?;
    capture_screen_png(png.path())?;
    let mut cmd = Command::new(runner);
    cmd.args(["-m"])
        .arg(&model)
        .args(["--image"])
        .arg(png.path())
        .args(["-p", prompt, "--n-predict", "256"])
        .creation_flags(0x08000000);
    if let Some(mmproj) = status.resolved_mmproj {
        cmd.arg("--mmproj").arg(mmproj);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Could not start VLM runner: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "VLM failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() {
        Err("VLM returned empty output.".into())
    } else {
        Ok(text.chars().take(6000).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_preset_reports_disabled() {
        let status = inspect(Path::new("."), &VlmConfig::default());
        assert!(!status.enabled);
        assert!(!status.ready);
    }

    #[test]
    fn rejects_missing_custom_model_file() {
        let cfg = VlmConfig {
            preset: VlmPreset::Custom,
            model_path: "nonexistent-model.gguf".into(),
            ..Default::default()
        };
        let status = inspect(Path::new("."), &cfg);
        assert!(status.enabled);
        assert!(!status.ready);
        assert!(status.resolved_model.is_none());
    }

    #[test]
    fn discovers_gguf_and_reports_missing_runner_and_mmproj() {
        let file = tempfile::Builder::new()
            .suffix(".gguf")
            .tempfile()
            .unwrap();
        let cfg = VlmConfig {
            preset: VlmPreset::Custom,
            model_path: file.path().display().to_string(),
            ..Default::default()
        };
        let status = inspect(Path::new("."), &cfg);
        assert!(status.enabled);
        assert!(!status.ready);
        assert!(status.resolved_model.is_some());
        assert!(status.summary.contains("Missing:"));
    }
}
