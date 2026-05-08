#[cfg(not(unix))]
compile_error!("player.rs requires a Unix platform (uses Unix domain sockets for mpv IPC)");

use anyhow::{Context, Result};
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static SOCKET_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_socket_path() -> PathBuf {
    let counter = SOCKET_COUNTER.fetch_add(1, Ordering::Relaxed);
    PathBuf::from(format!(
        "/tmp/sm-tui-mpv-{}-{}.sock",
        std::process::id(),
        counter
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
}

pub struct MpvHandle {
    child: Child,
    socket_path: PathBuf,
    pub state: PlaybackState,
}

impl MpvHandle {
    pub fn play(file: &Path) -> Result<Self> {
        let socket_path = next_socket_path();
        let ipc_arg = format!("--input-ipc-server={}", socket_path.display());

        let _ = std::fs::remove_file(&socket_path);

        let child = Command::new("mpv")
            .args([
                "--no-video",
                &ipc_arg,
                "--quiet",
                "--no-terminal",
                file.to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
            .context("Failed to spawn mpv. Is mpv installed?")?;

        Ok(MpvHandle {
            child,
            socket_path,
            state: PlaybackState::Playing,
        })
    }

    pub fn play_segment(file: &Path, start_sec: f64, length_sec: f64) -> Result<Self> {
        let socket_path = next_socket_path();
        let ipc_arg = format!("--input-ipc-server={}", socket_path.display());

        let _ = std::fs::remove_file(&socket_path);

        let child = Command::new("mpv")
            .args([
                "--no-video",
                &ipc_arg,
                "--quiet",
                "--no-terminal",
                "--start",
                &start_sec.to_string(),
                "--length",
                &length_sec.to_string(),
                file.to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
            .context("Failed to spawn mpv")?;

        Ok(MpvHandle {
            child,
            socket_path,
            state: PlaybackState::Playing,
        })
    }

    fn ipc_command(&self, raw: &str) -> Result<()> {
        let mut stream =
            UnixStream::connect(&self.socket_path).context("Failed to connect to mpv socket")?;
        let cmd = format!("{}\n", raw);
        stream.write_all(cmd.as_bytes())?;
        Ok(())
    }

    fn ipc_json(&self, command: serde_json::Value) -> Result<()> {
        let raw = serde_json::to_string(&command)?;
        self.ipc_command(&raw)
    }

    pub fn toggle_pause(&mut self) -> Result<()> {
        match self.state {
            PlaybackState::Playing => {
                self.ipc_json(serde_json::json!({"command": ["set_property", "pause", true]}))?;
                self.state = PlaybackState::Paused;
            }
            PlaybackState::Paused => {
                self.ipc_json(serde_json::json!({"command": ["set_property", "pause", false]}))?;
                self.state = PlaybackState::Playing;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn stop(&mut self) -> Result<()> {
        let _ = self.ipc_json(serde_json::json!({"command": ["quit"]}));
        self.child.kill().ok();
        let _ = std::fs::remove_file(&self.socket_path);
        self.state = PlaybackState::Stopped;
        Ok(())
    }

    pub fn seek(&self, seconds: f64) -> Result<()> {
        self.ipc_json(serde_json::json!({"command": ["seek", seconds, "relative"]}))
    }

    pub fn volume_up(&self) -> Result<()> {
        self.ipc_json(serde_json::json!({"command": ["add", "volume", 5]}))
    }

    pub fn volume_down(&self) -> Result<()> {
        self.ipc_json(serde_json::json!({"command": ["add", "volume", -5]}))
    }

    pub fn is_alive(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(Some(_)) => false,
            Ok(None) => true,
            Err(_) => false,
        }
    }
}

impl Drop for MpvHandle {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
