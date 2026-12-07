pub mod whisper;

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub const SAMPLE_RATE: u32 = 16_000;
pub const FRAME_SAMPLES: usize = 800; // 50 ms at 16 kHz

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_loopback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevicesSnapshot {
    pub system_outputs: Vec<AudioDeviceInfo>,
    pub microphones: Vec<AudioDeviceInfo>,
    pub backend_note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioChannelKind {
    System,
    Microphone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLevelsEvent {
    pub system_level: f32,
    pub mic_level: f32,
}

/// Computes a smooth 0.0..=1.0 meter level suitable for live UI VU meters.
pub fn compute_meter_level(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rms = compute_rms(samples);
    // Mild curve so typical speech (rms ~0.03..0.25) looks lively on the meter
    (rms * 4.5).sqrt().clamp(0.0, 1.0)
}

pub fn compute_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let norm = s as f64 / 32768.0;
            norm * norm
        })
        .sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

/// Encodes 16 kHz 16-bit mono PCM samples into a standard RIFF/WAVE byte buffer.
pub fn encode_wav_16k_mono(samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * 2; // 16k * 1ch * 2 bytes

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

/// Simple, low-overhead energy-based Voice Activity Detector for 50ms 16kHz frames.
pub struct SpeechSegmenter {
    threshold: f32,
    pre_roll_frames: usize,
    silence_trigger_frames: usize,
    min_speech_frames: usize,
    max_utterance_frames: usize,
    pre_roll: VecDeque<Vec<i16>>,
    active_samples: Vec<i16>,
    in_speech: bool,
    speech_frames: usize,
    trailing_silence_frames: usize,
    total_active_frames: usize,
}

impl SpeechSegmenter {
    pub fn new(threshold: f32) -> Self {
        Self {
            threshold,
            pre_roll_frames: 6,          // 300ms pre-roll
            silence_trigger_frames: 24,  // 1.2s pause ends utterance
            min_speech_frames: 10,       // at least 500ms of speech energy
            max_utterance_frames: 320,   // max 16s chunk before flushing
            pre_roll: VecDeque::with_capacity(8),
            active_samples: Vec::new(),
            in_speech: false,
            speech_frames: 0,
            trailing_silence_frames: 0,
            total_active_frames: 0,
        }
    }

    pub fn push_frame(&mut self, frame: &[i16]) -> Option<Vec<i16>> {
        let rms = compute_rms(frame);
        let is_voice = rms >= self.threshold;

        if !self.in_speech {
            if is_voice {
                self.in_speech = true;
                self.speech_frames = 1;
                self.trailing_silence_frames = 0;
                self.total_active_frames = 1;
                self.active_samples.clear();
                for pre in self.pre_roll.drain(..) {
                    self.active_samples.extend_from_slice(&pre);
                }
                self.active_samples.extend_from_slice(frame);
            } else {
                if self.pre_roll.len() >= self.pre_roll_frames {
                    self.pre_roll.pop_front();
                }
                self.pre_roll.push_back(frame.to_vec());
            }
            return None;
        }

        // Currently inside speech
        self.active_samples.extend_from_slice(frame);
        self.total_active_frames += 1;

        if is_voice {
            self.speech_frames += 1;
            self.trailing_silence_frames = 0;
        } else {
            self.trailing_silence_frames += 1;
        }

        let ended_by_silence = self.trailing_silence_frames >= self.silence_trigger_frames;
        let ended_by_length = self.total_active_frames >= self.max_utterance_frames;

        if ended_by_silence || ended_by_length {
            let valid = self.speech_frames >= self.min_speech_frames;
            let captured = std::mem::take(&mut self.active_samples);
            self.reset_active();
            if valid {
                return Some(captured);
            }
        }

        None
    }

    pub fn flush_now(&mut self) -> Option<Vec<i16>> {
        if !self.in_speech || self.speech_frames < 5 {
            return None;
        }
        let captured = std::mem::take(&mut self.active_samples);
        self.reset_active();
        Some(captured)
    }

    pub fn reset(&mut self) {
        self.pre_roll.clear();
        self.active_samples.clear();
        self.reset_active();
    }

    fn reset_active(&mut self) {
        self.in_speech = false;
        self.speech_frames = 0;
        self.trailing_silence_frames = 0;
        self.total_active_frames = 0;
    }
}

pub struct CaptureHandle {
    stop_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

pub fn parse_pactl_sources(
    raw_output: &str,
    default_sink: Option<&str>,
    default_source: Option<&str>,
) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>) {
    let expected_monitor = default_sink
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("{s}.monitor"));
    let default_src = default_source.map(str::trim).filter(|s| !s.is_empty());

    let mut system_outputs = Vec::new();
    let mut microphones = Vec::new();

    let mut current_name: Option<String> = None;
    let mut current_desc: Option<String> = None;

    let flush_source = |name_opt: &mut Option<String>,
                        desc_opt: &mut Option<String>,
                        sys: &mut Vec<AudioDeviceInfo>,
                        mics: &mut Vec<AudioDeviceInfo>| {
        if let Some(id) = name_opt.take() {
            let desc = desc_opt.take().unwrap_or_else(|| id.clone());
            let is_monitor = id.ends_with(".monitor")
                || desc.to_lowercase().starts_with("monitor of ");
            if is_monitor {
                let is_default = expected_monitor.as_deref() == Some(id.as_str());
                sys.push(AudioDeviceInfo {
                    id,
                    name: desc,
                    is_default,
                    is_loopback: true,
                });
            } else {
                let is_default = default_src == Some(id.as_str());
                mics.push(AudioDeviceInfo {
                    id,
                    name: desc,
                    is_default,
                    is_loopback: false,
                });
            }
        } else {
            *desc_opt = None;
        }
    };

    for line in raw_output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Source #") {
            flush_source(
                &mut current_name,
                &mut current_desc,
                &mut system_outputs,
                &mut microphones,
            );
        } else if let Some(rest) = trimmed.strip_prefix("Name:") {
            current_name = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            current_desc = Some(rest.trim().to_string());
        }
    }
    flush_source(
        &mut current_name,
        &mut current_desc,
        &mut system_outputs,
        &mut microphones,
    );

    // Ensure at least one default flag if lists are non-empty
    if !system_outputs.is_empty() && !system_outputs.iter().any(|d| d.is_default) {
        system_outputs[0].is_default = true;
    }
    if !microphones.is_empty() && !microphones.iter().any(|d| d.is_default) {
        microphones[0].is_default = true;
    }

    // Put default devices first for convenience
    system_outputs.sort_by_key(|d| !d.is_default);
    microphones.sort_by_key(|d| !d.is_default);

    (system_outputs, microphones)
}

// ============================================================================
// Linux Backend (PipeWire / PulseAudio via pactl & parec)
// ============================================================================
#[cfg(target_os = "linux")]
pub fn list_audio_devices() -> Result<AudioDevicesSnapshot, String> {
    use std::process::Command;

    let default_sink = Command::new("pactl")
        .arg("get-default-sink")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

    let default_source = Command::new("pactl")
        .arg("get-default-source")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

    let output = Command::new("pactl")
        .args(["list", "sources"])
        .output()
        .map_err(|e| {
            format!(
                "Could not run `pactl` to discover Linux audio devices ({e}). Ensure PipeWire/PulseAudio (`pulseaudio-utils`) is installed."
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`pactl list sources` failed: {}", stderr.trim()));
    }

    let raw = String::from_utf8_lossy(&output.stdout);
    let (system_outputs, microphones) =
        parse_pactl_sources(&raw, default_sink.as_deref(), default_source.as_deref());

    Ok(AudioDevicesSnapshot {
        system_outputs,
        microphones,
        backend_note: "Linux PipeWire / PulseAudio (native monitor loopback + mic)".into(),
    })
}

#[cfg(target_os = "linux")]
pub fn start_device_capture<F>(
    device_id: String,
    _is_loopback: bool,
    mut on_frame: F,
) -> Result<CaptureHandle, String>
where
    F: FnMut(&[i16]) + Send + 'static,
{
    use std::io::Read;
    use std::process::{Command, Stdio};

    let mut child = Command::new("parec")
        .args([
            "--device",
            &device_id,
            "--format=s16le",
            "--rate=16000",
            "--channels=1",
            "--latency-msec=50",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!(
                "Failed to launch `parec` for audio capture ({e}). Ensure `pulseaudio-utils` is installed."
            )
        })?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to attach stdout pipe to `parec`.".to_string())?;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();

    let join_handle = std::thread::spawn(move || {
        let mut raw_buf = [0u8; FRAME_SAMPLES * 2];
        let mut samples = [0i16; FRAME_SAMPLES];

        while !stop_clone.load(Ordering::Relaxed) {
            match stdout.read_exact(&mut raw_buf) {
                Ok(()) => {
                    for (idx, chunk) in raw_buf.chunks_exact(2).enumerate() {
                        samples[idx] = i16::from_le_bytes([chunk[0], chunk[1]]);
                    }
                    on_frame(&samples);
                }
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
    });

    Ok(CaptureHandle {
        stop_flag,
        join_handle: Some(join_handle),
    })
}

// ============================================================================
// Windows Backend (WASAPI Loopback + Microphone via cpal)
// ============================================================================
#[cfg(target_os = "windows")]
pub fn list_audio_devices() -> Result<AudioDevicesSnapshot, String> {
    use cpal::traits::{DeviceTrait, HostTrait};

    let host = cpal::default_host();
    let default_out_name = host.default_output_device().and_then(|d| d.name().ok());
    let default_in_name = host.default_input_device().and_then(|d| d.name().ok());

    let mut system_outputs = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let is_default = default_out_name.as_deref() == Some(name.as_str());
                system_outputs.push(AudioDeviceInfo {
                    id: name.clone(),
                    name: format!("System Output: {name}"),
                    is_default,
                    is_loopback: true,
                });
            }
        }
    }

    let mut microphones = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let is_default = default_in_name.as_deref() == Some(name.as_str());
                microphones.push(AudioDeviceInfo {
                    id: name.clone(),
                    name,
                    is_default,
                    is_loopback: false,
                });
            }
        }
    }

    system_outputs.sort_by_key(|d| !d.is_default);
    microphones.sort_by_key(|d| !d.is_default);

    Ok(AudioDevicesSnapshot {
        system_outputs,
        microphones,
        backend_note: "Windows WASAPI (native system loopback + microphone)".into(),
    })
}

#[cfg(target_os = "windows")]
pub fn start_device_capture<F>(
    device_id: String,
    is_loopback: bool,
    on_frame: F,
) -> Result<CaptureHandle, String>
where
    F: FnMut(&[i16]) + Send + 'static,
{
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::Mutex;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

    let join_handle = std::thread::spawn(move || {
        let host = cpal::default_host();
        let device = if is_loopback {
            host.output_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(device_id.as_str())))
                .or_else(|| host.default_output_device())
        } else {
            host.input_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(device_id.as_str())))
                .or_else(|| host.default_input_device())
        };

        let Some(device) = device else {
            let _ = ready_tx.send(Err("Selected audio device was not found.".into()));
            return;
        };

        let config_res = if is_loopback {
            device
                .default_output_config()
                .map_err(|e| format!("Failed to read output device config: {e}"))
        } else {
            device
                .default_input_config()
                .map_err(|e| format!("Failed to read input device config: {e}"))
        };

        let supported_config = match config_res {
            Ok(c) => c,
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };

        let channels = supported_config.channels() as usize;
        let in_rate = supported_config.sample_rate().0;
        let sample_format = supported_config.sample_format();
        let stream_config: cpal::StreamConfig = supported_config.into();

        let callback_state = Arc::new(Mutex::new((on_frame, Vec::<i16>::new(), 0.0f64)));

        let push_mono_f32 = {
            let state = callback_state.clone();
            move |mono: &[f32]| {
                let Ok(mut guard) = state.lock() else {
                    return;
                };
                let (ref mut cb, ref mut acc, ref mut phase) = *guard;
                let step = in_rate as f64 / SAMPLE_RATE as f64;
                let mut pos = *phase;
                while (pos as usize) < mono.len() {
                    let idx = pos as usize;
                    let s = mono[idx].clamp(-1.0, 1.0);
                    acc.push((s * 32767.0) as i16);
                    pos += step;
                    if acc.len() >= FRAME_SAMPLES {
                        let frame: Vec<i16> = acc.drain(..FRAME_SAMPLES).collect();
                        cb(&frame);
                    }
                }
                *phase = pos - mono.len() as f64;
                if *phase < 0.0 {
                    *phase = 0.0;
                }
            }
        };

        let err_fn = |err| {
            eprintln!("Audio stream error: {err}");
        };

        let stream_res = match sample_format {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| {
                    let mono: Vec<f32> = data
                        .chunks(channels.max(1))
                        .map(|ch| ch.iter().sum::<f32>() / ch.len() as f32)
                        .collect();
                    push_mono_f32(&mono);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| {
                    let mono: Vec<f32> = data
                        .chunks(channels.max(1))
                        .map(|ch| {
                            ch.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / ch.len() as f32
                        })
                        .collect();
                    push_mono_f32(&mono);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &stream_config,
                move |data: &[u16], _| {
                    let mono: Vec<f32> = data
                        .chunks(channels.max(1))
                        .map(|ch| {
                            ch.iter()
                                .map(|&s| (s as f32 / 32768.0) - 1.0)
                                .sum::<f32>()
                                / ch.len() as f32
                        })
                        .collect();
                    push_mono_f32(&mono);
                },
                err_fn,
                None,
            ),
            other => {
                let _ = ready_tx.send(Err(format!("Unsupported WASAPI sample format: {other:?}")));
                return;
            }
        };

        let stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                let _ = ready_tx.send(Err(format!("Failed to open audio stream: {e}")));
                return;
            }
        };

        if let Err(e) = stream.play() {
            let _ = ready_tx.send(Err(format!("Failed to start audio stream: {e}")));
            return;
        }

        let _ = ready_tx.send(Ok(()));

        while !stop_clone.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        drop(stream);
    });

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(CaptureHandle {
            stop_flag,
            join_handle: Some(join_handle),
        }),
        Ok(Err(e)) => {
            stop_flag.store(true, Ordering::SeqCst);
            let _ = join_handle.join();
            Err(e)
        }
        Err(_) => Err("Audio capture thread exited unexpectedly.".into()),
    }
}

// ============================================================================
// Fallback Backend (macOS / other)
// ============================================================================
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn list_audio_devices() -> Result<AudioDevicesSnapshot, String> {
    Ok(AudioDevicesSnapshot {
        system_outputs: vec![],
        microphones: vec![],
        backend_note: "Live system audio capture is currently supported on Linux and Windows.".into(),
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn start_device_capture<F>(
    _device_id: String,
    _is_loopback: bool,
    _on_frame: F,
) -> Result<CaptureHandle, String>
where
    F: FnMut(&[i16]) + Send + 'static,
{
    Err("Audio capture is currently supported on Linux and Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_wav_header_and_payload() {
        let samples = vec![0i16, 1000, -1000, 32767];
        let wav = encode_wav_16k_mono(&samples);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
    }

    #[test]
    fn parses_pactl_sources_into_loopback_and_microphones() {
        let sample = r#"
Source #45
	State: RUNNING
	Name: alsa_output.pci-0000.analog-stereo.monitor
	Description: Monitor of Built-in Audio Analog Stereo
Source #46
	State: IDLE
	Name: alsa_input.usb-Blue_Yeti.analog-stereo
	Description: Blue Yeti Stereo Microphone
"#;
        let (sys, mics) = parse_pactl_sources(
            sample,
            Some("alsa_output.pci-0000.analog-stereo"),
            Some("alsa_input.usb-Blue_Yeti.analog-stereo"),
        );
        assert_eq!(sys.len(), 1);
        assert!(sys[0].is_loopback);
        assert!(sys[0].is_default);
        assert_eq!(mics.len(), 1);
        assert!(!mics[0].is_loopback);
        assert!(mics[0].is_default);
    }

    #[test]
    fn vad_segments_speech_with_preroll_and_silence() {
        let mut vad = SpeechSegmenter::new(0.02);
        let quiet = vec![0i16; FRAME_SAMPLES];
        let loud = vec![6000i16; FRAME_SAMPLES];

        // Pre-roll quiet frames
        for _ in 0..4 {
            assert!(vad.push_frame(&quiet).is_none());
        }
        // 12 frames of speech (600ms)
        for _ in 0..12 {
            assert!(vad.push_frame(&loud).is_none());
        }
        // Trailing silence triggers completion
        let mut emitted = None;
        for _ in 0..30 {
            if let Some(seg) = vad.push_frame(&quiet) {
                emitted = Some(seg);
                break;
            }
        }
        let seg = emitted.expect("VAD should emit completed speech utterance");
        assert!(seg.len() >= FRAME_SAMPLES * 12);
    }
}
