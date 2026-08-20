use crate::config::Config;
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct WhisperServer {
    child: Child,
    pub base_url: String,
}

impl WhisperServer {
    pub fn spawn(cfg: &Config) -> Result<Self> {
        let bin = Path::new(&cfg.whisper_server);
        let work_dir = bin.parent().context("whisper_server parent dir")?;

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

        let base_url = cfg.base_url();
        wait_ready(&base_url, Duration::from_secs(90))?;
        tracing::info!("whisper-server ready at {base_url}");

        Ok(Self { child, base_url })
    }
}

impl Drop for WhisperServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait_ready(base_url: &str, timeout: Duration) -> Result<()> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()?;
    let start = Instant::now();
    let mut last_err = String::new();

    while start.elapsed() < timeout {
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
