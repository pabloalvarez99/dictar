mod asr;
mod audio;
mod cleanup;
mod config;
mod hotkey;
mod paste;
mod server;

use anyhow::Result;
use audio::Recorder;
use config::{data_dir, Config};
use hotkey::{parse_hotkey, HotkeyWatcher};
use server::WhisperServer;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

fn main() {
    if let Err(e) = run() {
        eprintln!("[dictar] error: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dictar=info,whisper-server=info".into()),
        )
        .with_target(false)
        .compact()
        .init();

    let (cfg, cfg_path) = Config::load()?;
    tracing::info!("config: {}", cfg_path.display());
    tracing::info!(
        "hotkey={} lang={} model={}",
        cfg.hotkey,
        cfg.language,
        cfg.model_path
    );

    // `dictar grabacion.wav`: transcribe una grabación que quedó guardada.
    if let Some(wav) = std::env::args_os().nth(1).map(PathBuf::from) {
        anyhow::ensure!(wav.is_file(), "no existe {}", wav.display());
        let _engine = WhisperServer::spawn(&cfg)?;
        println!("{}", asr::transcribe(&cfg, &wav)?.trim());
        return Ok(());
    }

    let _engine = WhisperServer::spawn(&cfg)?;

    let key = parse_hotkey(&cfg.hotkey)?;
    let mut watcher = HotkeyWatcher::new(key);

    let running = Arc::new(AtomicBool::new(true));
    {
        let r = running.clone();
        ctrlc::set_handler(move || {
            r.store(false, Ordering::SeqCst);
        })
        .ok();
    }

    println!("dictar listo.");
    println!("  Toggle grabación: {}", cfg.hotkey);
    println!("  Idioma: {}  |  auto_paste: {}", cfg.language, cfg.auto_paste);
    println!("  Config: {}", cfg_path.display());
    println!("  Ctrl+C para salir.\n");

    let mut recorder: Option<Recorder> = None;
    let mut rec_started: Option<Instant> = None;

    while running.load(Ordering::SeqCst) {
        if watcher.pressed_edge() {
            if recorder.is_none() {
                // START
                beep(cfg.beeps, true);
                match Recorder::start() {
                    Ok(r) => {
                        recorder = Some(r);
                        rec_started = Some(Instant::now());
                        tracing::info!("● grabando… ({} otra vez para parar)", cfg.hotkey);
                        println!("● grabando…");
                    }
                    Err(e) => {
                        tracing::error!("no se pudo abrir el mic: {e:#}");
                        println!("✗ mic error: {e:#}");
                    }
                }
            } else {
                // STOP → transcribe → paste
                beep(cfg.beeps, false);
                let rec = recorder.take().unwrap();
                let elapsed = rec_started.take().map(|t| t.elapsed());
                println!("■ procesando…");

                let wav = temp_wav_path()?;
                match rec.stop_to_wav(&wav) {
                    Ok(audio_dur) => {
                        tracing::info!(
                            "audio {:.1}s (wall {:?}) → {}",
                            audio_dur.as_secs_f32(),
                            elapsed,
                            wav.display()
                        );
                        match asr::take(&cfg, &wav) {
                            Ok(raw) => {
                                let text = if cfg.cleanup {
                                    cleanup::clean(&raw)
                                } else {
                                    raw.trim().to_string()
                                };
                                if text.is_empty() || (cfg.cleanup && cleanup::is_silence(&text)) {
                                    println!("(silencio, no se pega: «{}»)", raw.trim());
                                } else {
                                    println!("→ {text}");
                                    if let Err(e) = paste::deliver(&text, cfg.auto_paste) {
                                        tracing::error!("paste failed: {e:#}");
                                        println!("(no se pudo copiar o pegar; el texto está arriba: {e:#})");
                                    }
                                }
                            }
                            Err(e) => {
                                tracing::error!("ASR: {e:#}");
                                println!("✗ ASR: {e:#}");
                                println!("  Tu grabación quedó en {}", wav.display());
                                println!("  Para transcribirla: cerrá con Ctrl+C y corré `dictar` con esa ruta. Después borrala.");
                            }
                        }
                    }
                    Err(e) => {
                        tracing::error!("stop/wav: {e:#}");
                        println!("✗ audio: {e:#}");
                        let _ = std::fs::remove_file(&wav);
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(25));
    }

    tracing::info!("saliendo");
    Ok(())
}

fn temp_wav_path() -> Result<PathBuf> {
    let dir = data_dir()?.join("tmp");
    std::fs::create_dir_all(&dir).ok();
    Ok(dir.join(format!(
        "dictar-{}.wav",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    )))
}

#[cfg(windows)]
fn beep(enabled: bool, start: bool) {
    if !enabled {
        return;
    }
    // MessageBeep: simple, no extra crates
    unsafe {
        // 0xFFFFFFFF = default, MB_OK=0, MB_ICONASTERISK=0x40
        let t = if start { 0x40u32 } else { 0x10u32 };
        windows_sys_beep(t);
    }
}

#[cfg(windows)]
fn windows_sys_beep(t: u32) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBeep(u_type: u32) -> i32;
    }
    unsafe {
        let _ = MessageBeep(t);
    }
}

#[cfg(not(windows))]
fn beep(_enabled: bool, _start: bool) {}
