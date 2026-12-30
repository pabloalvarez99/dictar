use anyhow::{bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Grabación mono f32 → WAV PCM 16-bit 16 kHz (lo que espera whisper).
pub struct Recorder {
    stop: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<f32>>>,
    sample_rate: Arc<Mutex<u32>>,
    join: Option<thread::JoinHandle<Result<()>>>,
}

impl Recorder {
    pub fn start() -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let samples = Arc::new(Mutex::new(Vec::new()));
        let sample_rate = Arc::new(Mutex::new(16_000u32));

        let stop_c = stop.clone();
        let samples_c = samples.clone();
        let rate_c = sample_rate.clone();

        let (opened, is_open) = mpsc::channel();
        let join = thread::spawn(move || {
            let host = cpal::default_host();
            let device = host
                .default_input_device()
                .context("no default input device (mic)")?;
            let supported = device
                .default_input_config()
                .context("default input config")?;

            *rate_c.lock().unwrap() = supported.sample_rate().0;
            let channels = supported.channels() as usize;
            let sample_format = supported.sample_format();
            let config: StreamConfig = supported.into();

            let err_fn = |e| eprintln!("[dictar] audio stream error: {e}");

            let stream = match sample_format {
                SampleFormat::F32 => {
                    let samples = samples_c.clone();
                    let stop = stop_c.clone();
                    device.build_input_stream(
                        &config,
                        move |data: &[f32], _| {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            let mono = downmix_mono(data, channels);
                            samples.lock().unwrap().extend(mono);
                        },
                        err_fn,
                        None,
                    )?
                }
                SampleFormat::I16 => {
                    let samples = samples_c.clone();
                    let stop = stop_c.clone();
                    device.build_input_stream(
                        &config,
                        move |data: &[i16], _| {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            let f: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                            let mono = downmix_mono(&f, channels);
                            samples.lock().unwrap().extend(mono);
                        },
                        err_fn,
                        None,
                    )?
                }
                SampleFormat::U16 => {
                    let samples = samples_c.clone();
                    let stop = stop_c.clone();
                    device.build_input_stream(
                        &config,
                        move |data: &[u16], _| {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            let f: Vec<f32> = data
                                .iter()
                                .map(|&s| (s as f32 / 32768.0) - 1.0)
                                .collect();
                            let mono = downmix_mono(&f, channels);
                            samples.lock().unwrap().extend(mono);
                        },
                        err_fn,
                        None,
                    )?
                }
                other => bail!("unsupported sample format: {other:?}"),
            };

            stream.play()?;
            let _ = opened.send(());
            while !stop_c.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(20));
            }
            // drop stream
            Ok(())
        });

        // Sin micrófono el hilo termina con el motivo: se dice ahora, no después de dictar.
        if is_open.recv().is_err() {
            join.join()
                .map_err(|_| anyhow::anyhow!("audio thread panicked"))??;
            bail!("no se pudo abrir el micrófono");
        }

        Ok(Self {
            stop,
            samples,
            sample_rate,
            join: Some(join),
        })
    }

    pub fn stop_to_wav(mut self, path: &Path) -> Result<Duration> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            j.join()
                .map_err(|_| anyhow::anyhow!("audio thread panicked"))??;
        }

        let samples = self.samples.lock().unwrap().clone();
        let sr = *self.sample_rate.lock().unwrap();
        if samples.is_empty() {
            bail!("no audio captured (mic muted or empty)");
        }

        let duration = Duration::from_secs_f64(samples.len() as f64 / sr as f64);
        let resampled = if sr == 16_000 {
            samples
        } else {
            resample_linear(&samples, sr, 16_000)
        };

        write_wav_i16(path, &resampled, 16_000)?;
        Ok(duration)
    }
}

fn downmix_mono(data: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.to_vec();
    }
    data.chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

fn resample_linear(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f64 * ratio;
        let i0 = src.floor() as usize;
        let i1 = (i0 + 1).min(input.len() - 1);
        let t = (src - i0 as f64) as f32;
        out.push(input[i0] * (1.0 - t) + input[i1] * t);
    }
    out
}

fn write_wav_i16(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .with_context(|| format!("create wav {}", path.display()))?;
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer.write_sample(v)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Solo dice algo donde no hay micrófono, como en la CI: con uno, abrirlo sería grabar a alguien.
    #[test]
    fn without_a_microphone_it_does_not_say_it_is_recording() {
        if cpal::default_host().default_input_device().is_none() {
            assert!(Recorder::start().is_err());
        }
    }
}
