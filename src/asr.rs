use crate::config::Config;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Deserialize)]
struct InferenceJson {
    text: Option<String>,
    // some builds nest differently; keep flexible
    #[serde(default)]
    error: Option<String>,
}

/// Transcribe un dictado y borra la grabación. Si falla la deja: lo dictado no se puede repetir.
pub fn take(cfg: &Config, wav_path: &Path) -> Result<String> {
    let text = transcribe(cfg, wav_path)?;
    let _ = std::fs::remove_file(wav_path);
    Ok(text)
}

pub fn transcribe(cfg: &Config, wav_path: &Path) -> Result<String> {
    // Sin proxy ni redirecciones: con HTTP_PROXY puesto, el audio salía de este equipo.
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(180))
        .build()?;

    let file_bytes = std::fs::read(wav_path)
        .with_context(|| format!("read wav {}", wav_path.display()))?;

    let part = reqwest::blocking::multipart::Part::bytes(file_bytes)
        .file_name("audio.wav")
        .mime_str("audio/wav")?;

    let form = reqwest::blocking::multipart::Form::new()
        .part("file", part)
        .text("temperature", "0.0")
        .text("temperature_inc", "0.2")
        .text("response_format", "json")
        .text("language", cfg.language.clone())
        .text("prompt", cfg.prompt.clone());

    let resp = client
        .post(cfg.inference_url())
        .multipart(form)
        .send()
        .context("POST /inference")?;

    let status = resp.status();
    let body = resp.text().context("read inference body")?;
    if !status.is_success() {
        bail!("inference HTTP {status}: {body}");
    }

    // Prefer JSON; fallback to raw text
    if let Ok(j) = serde_json::from_str::<InferenceJson>(&body) {
        if let Some(err) = j.error {
            bail!("inference error: {err}");
        }
        if let Some(t) = j.text {
            return Ok(t);
        }
    }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(t) = v.get("text").and_then(|x| x.as_str()) {
            return Ok(t.to_string());
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// Responde a todo con `text` y cuenta los pedidos.
    fn serve(text: &'static str) -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let count = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                stream.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
                let mut buf = [0u8; 4096];
                while matches!(stream.read(&mut buf), Ok(n) if n > 0) {}
                let body = format!("{{\"text\":\"{text}\"}}");
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (port, hits)
    }

    #[test]
    fn a_failed_transcription_keeps_the_recording() {
        let mut cfg: Config = toml::from_str(include_str!("../config.default.toml")).unwrap();
        let wav = std::env::temp_dir().join(format!("dictar-falla-{}.wav", std::process::id()));
        std::fs::write(&wav, b"voz").unwrap();
        // Un puerto que nadie atiende: el motor se cerró.
        cfg.port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(take(&cfg, &wav).is_err());
        assert!(wav.is_file(), "se perdió la grabación");
        cfg.port = serve("listo").0;
        assert_eq!(take(&cfg, &wav).unwrap(), "listo");
        assert!(!wav.exists(), "quedó una grabación ya transcrita");
    }

    #[test]
    fn a_proxy_never_gets_the_audio() {
        let (engine, _) = serve("motor");
        let (proxy, seen) = serve("proxy");
        std::env::set_var("HTTP_PROXY", format!("http://127.0.0.1:{proxy}"));
        std::env::set_var("http_proxy", format!("http://127.0.0.1:{proxy}"));
        let mut cfg: Config = toml::from_str(include_str!("../config.default.toml")).unwrap();
        cfg.port = engine;
        let wav = std::env::temp_dir().join(format!("dictar-proxy-{}.wav", std::process::id()));
        std::fs::write(&wav, b"voz").unwrap();
        let text = transcribe(&cfg, &wav);
        let _ = std::fs::remove_file(&wav);
        assert_eq!(seen.load(Ordering::SeqCst), 0, "el audio pasó por el proxy");
        assert_eq!(text.unwrap(), "motor");
    }
}
