use anyhow::{bail, Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub hotkey: String,
    pub language: String,
    pub model_path: String,
    pub whisper_server: String,
    pub host: String,
    pub port: u16,
    pub threads: usize,
    pub prompt: String,
    pub auto_paste: bool,
    pub cleanup: bool,
    pub beeps: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "F9".into(),
            language: "es".into(),
            model_path: r"C:\Users\pablo\.cache\openwhispr\whisper-models\ggml-base.bin".into(),
            whisper_server: r"C:\Program Files\OpenWhispr\resources\bin\whisper-server-win32-x64.exe"
                .into(),
            host: "127.0.0.1".into(),
            port: 8178,
            threads: 6,
            prompt: "Transcripción en español chileno con puntuación correcta.".into(),
            auto_paste: true,
            cleanup: true,
            beeps: true,
        }
    }
}

impl Config {
    pub fn load() -> Result<(Self, PathBuf)> {
        let dir = config_dir()?;
        fs::create_dir_all(&dir).ok();
        let path = dir.join("config.toml");

        if !path.exists() {
            let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("config.default.toml");
            if bundled.exists() {
                fs::copy(&bundled, &path)
                    .with_context(|| format!("copy default config → {}", path.display()))?;
            } else {
                let default = Self::default();
                fs::write(&path, toml::to_string_pretty(&default)?)?;
            }
        }

        let raw = fs::read_to_string(&path)
            .with_context(|| format!("read config {}", path.display()))?;
        let cfg: Config = toml::from_str(&raw).context("parse config.toml")?;
        cfg.validate()?;
        Ok((cfg, path))
    }

    fn validate(&self) -> Result<()> {
        if !Path::new(&self.model_path).is_file() {
            bail!(
                "model not found: {}\nDescargá un GGML (ej. ggml-base.bin) o actualizá model_path.",
                self.model_path
            );
        }
        if !Path::new(&self.whisper_server).is_file() {
            bail!(
                "whisper-server not found: {}\nInstalá OpenWhispr o copiá whisper-server-win32-x64.exe + ggml*.dll al path.",
                self.whisper_server
            );
        }
        Ok(())
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    pub fn inference_url(&self) -> String {
        format!("{}/inference", self.base_url())
    }
}

pub fn config_dir() -> Result<PathBuf> {
    ProjectDirs::from("dev", "pablo", "dictar")
        .map(|p| p.config_dir().to_path_buf())
        .context("project dirs")
}

pub fn data_dir() -> Result<PathBuf> {
    ProjectDirs::from("dev", "pablo", "dictar")
        .map(|p| p.data_local_dir().to_path_buf())
        .context("data dirs")
}
