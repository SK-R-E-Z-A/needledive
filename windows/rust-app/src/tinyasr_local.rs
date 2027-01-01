//! Optional local speech backend using the TinyASR library and INT4 models
//! (https://huggingface.co/TelegramMessenger/TinyASR).
//!
//! Model files are downloaded separately into `data/models/tinyasr/` and are
//! never bundled with the app. The default Cactus Whistle path in
//! `cactus.rs` is unchanged; this module is only used when the speech backend
//! setting is set to `tinyasr`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Model file expected in `<data>/models/tinyasr/` when no explicit path is set.
pub const DEFAULT_PACK: &str = "en-es-it-pt.tzf";
/// VAD file expected next to the .tzf pack.
pub const DEFAULT_VAD: &str = "silero_vad.onnx";

/// Model files chosen from the settings: explicit paths win, blank means
/// auto-detect in `<root>/models/tinyasr/` (first `.tzf` pack and Silero VAD).
pub fn resolve(root: &Path, model: &str, vad: &str) -> (PathBuf, PathBuf) {
    let dir = root.join("models/tinyasr");
    let model_path = if !model.trim().is_empty() {
        PathBuf::from(model.trim())
    } else {
        let preferred = dir.join(DEFAULT_PACK);
        if preferred.is_file() {
            preferred
        } else {
            let mut packs: Vec<PathBuf> = std::fs::read_dir(&dir)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("tzf"))
                })
                .collect();
            packs.sort();
            packs.into_iter().next().unwrap_or(preferred)
        }
    };
    let vad_path = if !vad.trim().is_empty() {
        PathBuf::from(vad.trim())
    } else {
        dir.join(DEFAULT_VAD)
    };
    (model_path, vad_path)
}

/// Short status line for the settings screen.
pub fn status(root: &Path, model: &str, vad: &str) -> String {
    let (model_path, vad_path) = resolve(root, model, vad);
    match (model_path.is_file(), vad_path.is_file()) {
        (true, true) => {
            let name = model_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("model.tzf");
            format!(
                "TinyASR ready: {name} and {} present. Language codes come from the chosen pack (English pack: en, es, it, pt).",
                vad_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(DEFAULT_VAD)
            )
        }
        (false, true) => format!(
            "TinyASR model pack missing: expected a .tzf file at {}",
            model_path.display()
        ),
        (true, false) => format!(
            "TinyASR VAD missing: expected silero_vad.onnx at {}",
            vad_path.display()
        ),
        (false, false) => format!(
            "TinyASR models not downloaded yet (expected {} and {}). Use the download button below or place a pack there yourself.",
            model_path.display(),
            vad_path.display()
        ),
    }
}

/// Picks the single language code to hand to TinyASR. Blank means English when
/// the model has it, else the model's first language. Regional tags like
/// `en-US` fall back to their base code; unsupported languages explain which
/// codes the installed pack recognizes.
pub fn pick_lang(codes: &[&str], requested: &str) -> Result<String, String> {
    if codes.is_empty() {
        return Err("TinyASR model has no languages".into());
    }
    let raw = requested.trim().to_lowercase().replace('_', "-");
    if raw.is_empty() {
        if let Some(en) = codes.iter().find(|c| c.eq_ignore_ascii_case("en")) {
            return Ok((*en).to_owned());
        }
        return Ok(codes[0].to_owned());
    }
    let base = raw.split('-').next().unwrap_or(&raw);
    let exact = codes.iter().find(|c| c.eq_ignore_ascii_case(&raw));
    let by_base = codes.iter().find(|c| {
        c.eq_ignore_ascii_case(base)
            || c.split(['-', '_'])
                .next()
                .is_some_and(|part| part.eq_ignore_ascii_case(base))
    });
    exact
        .or(by_base)
        .map(|c| (*c).to_owned())
        .ok_or_else(|| {
            format!(
                "TinyASR model does not include language '{requested}' (this pack supports: {}). Download a TinyASR pack for that language or pick another speech language.",
                codes.join(", ")
            )
        })
}

/// Loads the cached models for these paths (loads on first use or when the
/// selected files change).
fn load_models(
    model: &Path,
    vad: &Path,
) -> Result<std::sync::MutexGuard<'static, Option<Cached>>, String> {
    if !model.is_file() {
        return Err(format!(
            "TinyASR model not found at {}. Download the TinyASR model pack in Settings → Speech model, or place a .tzf file there.",
            model.display()
        ));
    }
    if !vad.is_file() {
        return Err(format!(
            "TinyASR VAD model not found at {}. Download Silero VAD (silero_vad.onnx) next to the TinyASR model.",
            vad.display()
        ));
    }
    static CACHE: Mutex<Option<Cached>> = Mutex::new(None);
    let mut guard = CACHE.lock().map_err(|e| e.to_string())?;
    let same = guard.as_ref().is_some_and(|c| c.model == model && c.vad == vad);
    if !same {
        let asr = std::fs::read(model)
            .map_err(|e| format!("Could not read TinyASR model {}: {e}", model.display()))?;
        let vad_bytes = std::fs::read(vad)
            .map_err(|e| format!("Could not read TinyASR VAD {}: {e}", vad.display()))?;
        let mut models = ::tinyasr::Models::load(::tinyasr::Files {
            asr: &asr,
            vad: &vad_bytes,
        })
        .map_err(|e| format!("Could not load TinyASR model: {e}"))?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(1);
        models.set_threads(threads);
        *guard = Some(Cached {
            model: model.to_path_buf(),
            vad: vad.to_path_buf(),
            models,
        });
    }
    Ok(guard)
}

struct Cached {
    model: PathBuf,
    vad: PathBuf,
    models: ::tinyasr::Models,
}

/// Transcribes a WAV clip with TinyASR. The clip may be any sample rate or
/// channel count; it is mixed to mono and linearly resampled to 16 kHz as the
/// library requires. The installed crate version (0.1.0) has no keyword/hotword
/// biasing; learned-usage corrections still apply after transcription.
pub fn transcribe(
    wav: &Path,
    model: &Path,
    vad: &Path,
    language: &str,
) -> Result<String, String> {
    let audio = read_wav_16k(wav)?;
    if audio.is_empty() {
        return Ok(String::new());
    }
    let guard = load_models(model, vad)?;
    let cached = guard
        .as_ref()
        .ok_or("TinyASR models were not loaded")?;
    let codes = cached.models.langs();
    let lang = pick_lang(&codes, language)?;
    let langs = [lang.as_str()];
    let tr = ::tinyasr::Transcription::new(&cached.models, &audio, &langs, ::tinyasr::DEFAULT_BEAM);
    let mut text = String::new();
    for piece in tr {
        for word in piece {
            let token = word.text.trim();
            if token.is_empty() {
                continue;
            }
            if !text.is_empty() && !word.join {
                text.push(' ');
            }
            text.push_str(token);
        }
    }
    Ok(text.trim().to_owned())
}

/// Reads a WAV file into mono 16 kHz f32 samples in [-1, 1].
pub fn read_wav_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("Could not read audio clip: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| s.map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?,
        hound::SampleFormat::Int => {
            if spec.bits_per_sample <= 16 {
                reader
                    .samples::<i16>()
                    .map(|s| s.map(|v| v as f32 / 32768.0).map_err(|e| e.to_string()))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                reader
                    .samples::<i32>()
                    .map(|s| s.map(|v| v as f32 / 2147483648.0).map_err(|e| e.to_string()))
                    .collect::<Result<Vec<_>, _>>()?
            }
        }
    };
    let mono: Vec<f32> = raw
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok(resample_to_16k(&mono, spec.sample_rate))
}

/// Linear resampling to the 16 kHz mono rate TinyASR expects.
pub fn resample_to_16k(input: &[f32], rate: u32) -> Vec<f32> {
    if rate == 16_000 || rate == 0 || input.is_empty() {
        return input.to_vec();
    }
    let ratio = 16_000.0 / rate as f64;
    let out_len = ((input.len() as f64) * ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f64 / ratio;
        let idx = src.floor() as usize;
        let frac = (src - idx as f64) as f32;
        let a = input.get(idx).copied().unwrap_or(0.0);
        let b = input.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_supported_languages_and_normalizes_regional_tags() {
        let codes = ["en", "es", "it", "pt"];
        assert_eq!(pick_lang(&codes, "en").unwrap(), "en");
        assert_eq!(pick_lang(&codes, "EN-us").unwrap(), "en");
        assert_eq!(pick_lang(&codes, "pt_BR").unwrap(), "pt");
        assert_eq!(pick_lang(&codes, "").unwrap(), "en");
        let err = pick_lang(&codes, "fr").unwrap_err();
        assert!(err.contains("fr"));
        assert!(err.contains("en, es, it, pt"));
    }

    #[test]
    fn empty_language_prefers_english_or_first_available() {
        assert_eq!(pick_lang(&["es", "en"], "").unwrap(), "en");
        assert_eq!(pick_lang(&["ja", "ko"], "").unwrap(), "ja");
    }

    #[test]
    fn resamples_device_rate_to_16k_and_preserves_signal() {
        let rate = 48_000u32;
        let samples: Vec<f32> = (0..rate)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 0.25)
            .collect();
        let out = resample_to_16k(&samples, rate);
        assert_eq!(out.len(), 16_000);
        let peak = out.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.25).abs() < 0.02, "peak {peak}");
        assert_eq!(resample_to_16k(&[0.1, 0.2], 16_000), vec![0.1, 0.2]);
    }

    #[test]
    fn reads_stereo_wav_as_mono_16k() {
        let file = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .unwrap();
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 32_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::new(file.reopen().unwrap(), spec).unwrap();
        for _ in 0..32_000 {
            writer.write_sample(16_384i16).unwrap();
            writer.write_sample(-16_384i16).unwrap();
        }
        writer.finalize().unwrap();
        let audio = read_wav_16k(file.path()).unwrap();
        assert_eq!(audio.len(), 16_000);
        assert!(audio.iter().all(|v| v.abs() < 0.001), "average of L/R should cancel");
    }

    #[test]
    fn resolves_blank_paths_to_the_default_pack() {
        let root = std::env::temp_dir().join(format!("ndtinyasr-{}", std::process::id()));
        let dir = root.join("models/tinyasr");
        std::fs::create_dir_all(&dir).unwrap();
        let (model, vad) = resolve(&root, "", "");
        assert_eq!(model, dir.join(DEFAULT_PACK));
        assert_eq!(vad, dir.join(DEFAULT_VAD));
        let _ = std::fs::remove_dir_all(root);
    }
}
