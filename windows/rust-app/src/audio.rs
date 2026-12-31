use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample, Stream};
use std::sync::{Arc, Mutex};
use tempfile::NamedTempFile;

/// Target RMS (~-22 dBFS) used when levelling a captured clip for transcription.
const TARGET_RMS: f32 = 0.08;
/// Maximum linear gain applied while normalizing quiet microphones (~18 dB).
const MAX_GAIN: f32 = 8.0;

/// One-pole high-pass filter (~80 Hz) that removes DC offset and low rumble
/// before the clip is sent to the speech model.
fn high_pass(samples: &mut [f32], rate: u32) {
    if samples.is_empty() || rate == 0 {
        return;
    }
    let dt = 1.0 / rate as f32;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * 80.0);
    let alpha = rc / (rc + dt);
    let mut prev_x = samples[0];
    let mut prev_y = 0.0f32;
    for sample in samples.iter_mut() {
        let x = *sample;
        let y = alpha * (prev_y + x - prev_x);
        prev_y = y;
        prev_x = x;
        *sample = y;
    }
}

/// Scales a clip toward a consistent loudness without clipping. Silence is
/// left untouched so empty recordings stay empty.
fn normalize(samples: &mut [f32]) {
    if samples.is_empty() {
        return;
    }
    let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
    if rms < 1e-5 {
        return;
    }
    let peak = samples.iter().fold(0.0f32, |max, v| max.max(v.abs()));
    let mut gain = TARGET_RMS / rms;
    if peak > 0.0 {
        gain = gain.min(0.95 / peak);
    }
    let gain = gain.clamp(0.05, MAX_GAIN);
    for sample in samples.iter_mut() {
        *sample = (*sample * gain).clamp(-1.0, 1.0);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EndpointConfig {
    pub threshold: f32,
    pub silence_ms: u32,
}

impl Default for EndpointConfig {
    fn default() -> Self {
        Self {
            threshold: 0.012,
            silence_ms: 1100,
        }
    }
}

pub struct Capture {
    _stream: Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    channels: usize,
    endpoint: Endpoint,
    config: EndpointConfig,
}

#[derive(Default)]
struct Endpoint {
    frames: usize,
    voiced: usize,
    quiet: usize,
    heard_speech: bool,
}

impl Endpoint {
    fn observe(&mut self, energy: f32, frames: usize, rate: usize, config: EndpointConfig) -> bool {
        self.frames += frames;
        if energy >= config.threshold {
            self.voiced += frames;
            self.quiet = 0;
            if self.voiced >= rate * 16 / 100 {
                self.heard_speech = true;
            }
        } else {
            self.quiet += frames;
            if !self.heard_speech && self.quiet > rate / 5 {
                self.voiced = 0;
            }
        }
        let silence_frames = rate * config.silence_ms as usize / 1000;
        (self.heard_speech && self.quiet >= silence_frames)
            || (!self.heard_speech && self.frames >= rate * 8)
    }
}

fn stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let limit = config.sample_rate.0 as usize * config.channels as usize * 30;
    device
        .build_input_stream(
            config,
            move |input: &[T], _| {
                if let Ok(mut out) = samples.lock() {
                    let count = input.len().min(limit.saturating_sub(out.len()));
                    out.extend(input[..count].iter().map(|v| f32::from_sample(*v)));
                }
            },
            |e| eprintln!("Audio input: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Names of available microphone input devices, for the Settings picker.
pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            if let Ok(name) = device.name() {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

fn pick_input_device(name: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if let Some(wanted) = name.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(devices) = host.input_devices() {
            for device in devices {
                if device.name().ok().as_deref() == Some(wanted) {
                    return Ok(device);
                }
            }
        }
        return Err(format!(
            "Microphone “{wanted}” was not found. Pick another in Settings."
        ));
    }
    host.default_input_device().ok_or("No microphone found".into())
}

/// Starts capture on a named input device (or the system default when blank).
pub fn start_with_config_device(
    config: EndpointConfig,
    device_name: Option<&str>,
) -> Result<Capture, String> {
    let device = pick_input_device(device_name)?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let stream_config: cpal::StreamConfig = supported.into();
    let samples = Arc::new(Mutex::new(Vec::new()));
    let stream = match format {
        cpal::SampleFormat::F32 => stream::<f32>(&device, &stream_config, samples.clone()),
        cpal::SampleFormat::I16 => stream::<i16>(&device, &stream_config, samples.clone()),
        cpal::SampleFormat::U16 => stream::<u16>(&device, &stream_config, samples.clone()),
        _ => Err(format!("Unsupported input format: {format:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Capture {
        _stream: stream,
        samples,
        rate: stream_config.sample_rate.0,
        channels: stream_config.channels as usize,
        endpoint: Endpoint::default(),
        config,
    })
}

impl Capture {
    /// Current input loudness (RMS of the last ~100 ms), used for the live level meter.
    pub fn level(&self) -> f32 {
        let Ok(samples) = self.samples.lock() else {
            return 0.0;
        };
        let channels = self.channels.max(1);
        let frames = samples.len() / channels;
        let take = (self.rate as usize / 10).max(1).min(frames);
        if take == 0 {
            return 0.0;
        }
        let start = (frames - take) * channels;
        let sum: f32 = samples[start..start + take * channels]
            .iter()
            .map(|v| v * v)
            .sum();
        (sum / (take * channels) as f32).sqrt().clamp(0.0, 1.0)
    }
    pub fn heard_speech(&self) -> bool {
        self.endpoint.heard_speech
    }
    pub fn speech_finished(&mut self) -> bool {
        let Ok(samples) = self.samples.lock() else {
            return false;
        };
        let rate = self.rate as usize;
        let block = (rate / 50).max(1);
        let available = samples.len() / self.channels;
        while self.endpoint.frames + block <= available {
            let start = self.endpoint.frames * self.channels;
            let end = (self.endpoint.frames + block) * self.channels;
            let energy = (samples[start..end].iter().map(|v| v * v).sum::<f32>()
                / (end - start) as f32)
                .sqrt();
            if self.endpoint.observe(energy, block, rate, self.config) {
                return true;
            }
        }
        false
    }
    pub fn seconds(&self) -> f32 {
        self.samples
            .lock()
            .map(|s| s.len() as f32 / self.channels as f32 / self.rate as f32)
            .unwrap_or(0.0)
    }
    /// Writes the audio captured so far as a WAV clip and clears the buffer
    /// so the stream can keep running for the next utterance.
    pub fn take_clip(&mut self) -> Result<NamedTempFile, String> {
        let taken = {
            let mut samples = self.samples.lock().map_err(|e| e.to_string())?;
            std::mem::take(&mut *samples)
        };
        self.endpoint = Endpoint::default();
        write_clip(&taken, self.rate, self.channels)
    }
    pub fn finish(self) -> Result<NamedTempFile, String> {
        let Self {
            _stream,
            samples,
            rate,
            channels,
            ..
        } = self;
        drop(_stream);
        let samples = samples.lock().map_err(|e| e.to_string())?;
        write_clip(&samples, rate, channels)
    }
}

fn write_clip(samples: &[f32], rate: u32, channels: usize) -> Result<NamedTempFile, String> {
    let mut mono: Vec<f32> = samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    if mono.is_empty() {
        return Err("No audio captured".into());
    }
    high_pass(&mut mono, rate);
    normalize(&mut mono);
    // Cactus accepts any WAV sample rate, so the clip is written at the
    // device's native rate instead of being linearly resampled to 16 kHz.
    let file = tempfile::Builder::new()
        .suffix(".wav")
        .tempfile()
        .map_err(|e| e.to_string())?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(file.reopen().map_err(|e| e.to_string())?, spec)
        .map_err(|e| e.to_string())?;
    for sample in &mono {
        writer
            .write_sample((sample.clamp(-1.0, 1.0) * 32767.0) as i16)
            .map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_pass_removes_dc_offset_and_leaves_quiet() {
        let rate: u32 = 16_000;
        let mut samples = vec![0.5f32; rate as usize];
        high_pass(&mut samples, rate);
        let tail = &samples[rate as usize / 2..];
        let mean = tail.iter().sum::<f32>() / tail.len() as f32;
        assert!(mean.abs() < 0.001, "mean {mean}");
        assert!(tail.iter().all(|v| v.abs() < 0.001));
    }

    #[test]
    fn high_pass_keeps_speech_band_signal() {
        let rate: u32 = 16_000;
        let mut samples: Vec<f32> = (0..rate)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 0.1)
            .collect();
        let before = samples.clone();
        high_pass(&mut samples, rate);
        let tail = &samples[rate as usize / 4..];
        let rms = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt();
        let expected = 0.1 / 2f32.sqrt();
        assert!((rms - expected).abs() < 0.01, "rms {rms}");
        assert!(!before.is_empty());
    }

    #[test]
    fn normalize_raises_quiet_speech_and_preserves_silence() {
        let rate = 16_000;
        let mut quiet: Vec<f32> = (0..rate)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 0.02)
            .collect();
        normalize(&mut quiet);
        let rms = (quiet.iter().map(|v| v * v).sum::<f32>() / quiet.len() as f32).sqrt();
        let peak = quiet.iter().fold(0.0f32, |max, v| max.max(v.abs()));
        assert!(rms > 0.05, "rms {rms}");
        assert!(peak <= 0.95 + 1e-4, "peak {peak}");
        let mut silence = vec![0.0f32; 100];
        normalize(&mut silence);
        assert!(silence.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn endpoint_waits_for_speech_then_a_pause() {
        let mut endpoint = Endpoint::default();
        let config = EndpointConfig::default();
        for _ in 0..50 {
            assert!(!endpoint.observe(0.001, 20, 1000, config));
        }
        for _ in 0..10 {
            assert!(!endpoint.observe(0.1, 20, 1000, config));
        }
        for _ in 0..54 {
            assert!(!endpoint.observe(0.001, 20, 1000, config));
        }
        assert!(endpoint.observe(0.001, 20, 1000, config));
    }

    #[test]
    fn endpoint_times_out_without_speech() {
        let mut endpoint = Endpoint::default();
        let config = EndpointConfig::default();
        for _ in 0..399 {
            assert!(!endpoint.observe(0.001, 20, 1000, config));
        }
        assert!(endpoint.observe(0.001, 20, 1000, config));
        assert!(!endpoint.heard_speech);
    }

    #[test]
    fn endpoint_respects_custom_threshold_and_silence() {
        let mut endpoint = Endpoint::default();
        let config = EndpointConfig {
            threshold: 0.05,
            silence_ms: 500,
        };
        for _ in 0..20 {
            assert!(!endpoint.observe(0.03, 20, 1000, config));
        }
        assert!(!endpoint.heard_speech);
        for _ in 0..10 {
            assert!(!endpoint.observe(0.08, 20, 1000, config));
        }
        assert!(endpoint.heard_speech);
        for _ in 0..24 {
            assert!(!endpoint.observe(0.01, 20, 1000, config));
        }
        assert!(endpoint.observe(0.01, 20, 1000, config));
    }
}
