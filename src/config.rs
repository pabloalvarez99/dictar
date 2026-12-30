use anyhow::{bail, Context, Result};
use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use std::fs;
use std::net::Ipv4Addr;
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

/// La configuración que se copia la primera vez. Va dentro del programa: sirve en cualquier equipo.
const DEFAULT: &str = include_str!("../config.default.toml");

impl Config {
    pub fn load() -> Result<(Self, PathBuf)> {
        let dir = config_dir()?;
        fs::create_dir_all(&dir).ok();
        let path = dir.join("config.toml");

        if !path.exists() {
            fs::write(&path, DEFAULT)
                .with_context(|| format!("write default config → {}", path.display()))?;
        }

        let raw = fs::read_to_string(&path)
            .with_context(|| format!("read config {}", path.display()))?;
        let cfg = Self::parse(&raw)?;
        cfg.validate()
            .with_context(|| format!("revisá {}", path.display()))?;
        Ok((cfg, path))
    }

    fn parse(raw: &str) -> Result<Self> {
        let mut cfg: Config = toml::from_str(raw).context("parse config.toml")?;
        cfg.model_path = expand_home(&cfg.model_path);
        cfg.whisper_server = expand_home(&cfg.whisper_server);
        cfg.check_host()?;
        Ok(cfg)
    }

    /// El audio va solo al motor de este mismo equipo.
    fn check_host(&self) -> Result<()> {
        match self.host.parse::<Ipv4Addr>() {
            Ok(ip) if ip.is_loopback() => Ok(()),
            _ => bail!(
                "host = \"{}\" no es este equipo. Usá 127.0.0.1: dictar no manda audio afuera.",
                self.host
            ),
        }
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

/// «~» al principio es la carpeta de quien usa el programa.
fn expand_home(path: &str) -> String {
    match (path.strip_prefix('~'), UserDirs::new()) {
        (Some(rest), Some(user)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            format!("{}{rest}", user.home_dir().display())
        }
        _ => path.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_config_is_for_whoever_runs_it() {
        let home = UserDirs::new().unwrap().home_dir().display().to_string();
        let cfg = Config::parse(DEFAULT).unwrap();
        assert!(cfg.model_path.starts_with(&home), "{}", cfg.model_path);
        assert!(!DEFAULT.contains("Users"), "ruta de otra persona");
    }

    #[test]
    fn audio_goes_only_to_this_computer() {
        for host in ["0.0.0.0", "192.168.1.20", "example.com", "127.0.0.1.example.com"] {
            let raw = DEFAULT.replace("127.0.0.1\"", &format!("{host}\""));
            assert!(Config::parse(&raw).is_err(), "{host}");
        }
    }
}
