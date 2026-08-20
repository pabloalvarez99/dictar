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

pub fn transcribe(cfg: &Config, wav_path: &Path) -> Result<String> {
    let client = reqwest::blocking::Client::builder()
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
