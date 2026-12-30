#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod app;
mod audio;
mod cactus;
mod eval;
mod learning;
mod memory;
mod models;
mod profile;
mod screen;
mod system;
mod tray;
mod vlm;
mod win;

fn self_test() -> Result<(), String> {
    use std::path::Path;
    let root = std::env::var_os("NEEDLEDIVE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("data"));
    let engine = cactus::defaults(&root);
    engine.probe_needle()?;
    let action = engine.propose("Open calculator", "Project: self test")?;
    if !matches!(action, Some(cactus::Proposal::Calculator)) {
        return Err("Needle did not propose Calculator".into());
    }
    let wav = tempfile::Builder::new()
        .suffix(".wav")
        .tempfile()
        .map_err(|e| e.to_string())?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(wav.reopen().map_err(|e| e.to_string())?, spec)
        .map_err(|e| e.to_string())?;
    for _ in 0..16000 {
        writer.write_sample(0i16).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    let text = engine.transcribe(wav.path(), &[], "en")?;
    println!(
        "Cactus self-test passed. Silence transcription length: {}",
        text.len()
    );
    Ok(())
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--evaluate") {
        match eval::run() {
            Ok(true) => return Ok(()),
            Ok(false) => std::process::exit(2),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    if std::env::args().any(|a| a == "--self-test") {
        if let Err(error) = self_test() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if !system::ensure_single_instance() {
        if let Some(hwnd) = win::app_window() {
            win::bring_to_front(hwnd);
        }
        return Ok(());
    }
    let mut options = eframe::NativeOptions::default();
    // The orb paints a transparent window; the full window clears with an opaque color.
    options.viewport = app::startup_viewport().with_transparent(true);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/logo.png")) {
        let rgba = img.into_rgba8();
        let (width, height) = rgba.dimensions();
        options.viewport = options.viewport.with_icon(eframe::egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        });
    }
    eframe::run_native(
        "NeedleDive",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(eframe::egui::Visuals::dark());
            Ok(Box::new(app::App::new(cc.egui_ctx.clone())))
        }),
    )
}
