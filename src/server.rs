use crate::config::Config;
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct WhisperServer {
    child: Child,
}

impl WhisperServer {
    pub fn spawn(cfg: &Config) -> Result<Self> {
        let bin = Path::new(&cfg.whisper_server);
        let work_dir = bin.parent().context("whisper_server parent dir")?;

        // Con el puerto ocupado contestaría otro programa, y el audio se le mandaría a él.
        TcpListener::bind((cfg.host.as_str(), cfg.port)).with_context(|| {
            format!("el puerto {} está ocupado: cerrá el otro dictar o cambiá `port`", cfg.port)
        })?;

        // CPU only: 1050 Ti is unstable for long workloads; base fits RAM fine.
        let mut cmd = Command::new(bin);
        cmd.current_dir(work_dir)
            .arg("-m")
            .arg(&cfg.model_path)
            .arg("-l")
            .arg(&cfg.language)
            .arg("-t")
            .arg(cfg.threads.to_string())
            .arg("--host")
            .arg(&cfg.host)
            .arg("--port")
            .arg(cfg.port.to_string())
            .arg("-nt")
            .arg("-sns")
            .arg("--prompt")
            .arg(&cfg.prompt)
            .arg("--no-gpu")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        tracing::info!(
            "starting whisper-server model={} port={} threads={}",
            cfg.model_path,
            cfg.port,
            cfg.threads
        );

        let mut child = cmd.spawn().with_context(|| {
            format!(
                "spawn whisper-server from {} (cwd={})",
                bin.display(),
                work_dir.display()
            )
        })?;

        // Log stderr in background (model load messages live there)
        if let Some(stderr) = child.stderr.take() {
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().flatten() {
                    tracing::debug!(target: "whisper-server", "{line}");
                }
            });
        }
        if let Some(stdout) = child.stdout.take() {
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().flatten() {
                    tracing::debug!(target: "whisper-server", "{line}");
                }
            });
        }

        // Desde aquí, si algo falla, Drop cierra el motor.
        let mut server = Self { child };
        let base_url = cfg.base_url();
        server.wait_ready(&base_url, Duration::from_secs(90))?;
        tracing::info!("whisper-server ready at {base_url}");

        Ok(server)
    }

    fn wait_ready(&mut self, base_url: &str, timeout: Duration) -> Result<()> {
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(2))
            .build()?;
        let start = Instant::now();
        let mut last_err = String::new();

        while start.elapsed() < timeout {
            if let Some(status) = self.child.try_wait()? {
                bail!("whisper-server se cerró al partir ({status}). Con RUST_LOG=whisper-server=debug se ve el motivo.");
            }
            // whisper-server binds after model load; GET / returns 200 when up
            match client.get(base_url).send() {
                Ok(resp) if resp.status().is_success() || resp.status().as_u16() == 404 => {
                    return Ok(());
                }
                Ok(resp) => {
                    last_err = format!("HTTP {}", resp.status());
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
            thread::sleep(Duration::from_millis(400));
        }
        bail!("whisper-server not ready within {timeout:?}: {last_err}");
    }
}

impl Drop for WhisperServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_program_on_the_port_is_not_taken_for_the_engine() {
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut cfg: Config = toml::from_str(include_str!("../config.default.toml")).unwrap();
        cfg.port = other.local_addr().unwrap().port();
        cfg.whisper_server = std::env::current_exe().unwrap().display().to_string();
        let err = WhisperServer::spawn(&cfg).err().expect("aceptó el puerto ocupado");
        assert!(format!("{err:#}").contains("ocupado"), "{err:#}");
    }
}
