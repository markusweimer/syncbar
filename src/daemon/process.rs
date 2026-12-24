use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::sync::watch;
use tracing::{error, info, warn};

#[derive(Clone, Debug, PartialEq)]
pub enum DaemonStatus {
    NotStarted,
    Starting,
    Running { pid: u32 },
    Restarting,
    Stopped,
    Failed(String),
}

pub struct DaemonProcess {
    #[allow(dead_code)] // will be used for status display in future phases
    pub status_rx: watch::Receiver<DaemonStatus>,
    control_tx: tokio::sync::mpsc::Sender<ControlMessage>,
    // Always holds the PID of the running child (0 when not running).
    // Updated atomically by the daemon task; read by kill_sync on the main thread.
    child_pid: Arc<AtomicU32>,
}

#[allow(dead_code)] // Restart used in future phases
enum ControlMessage {
    Stop,
    Restart,
}

impl DaemonProcess {
    pub fn new(binary_path: PathBuf, config_dir: PathBuf) -> Self {
        let (status_tx, status_rx) = watch::channel(DaemonStatus::NotStarted);
        let (control_tx, mut control_rx) = tokio::sync::mpsc::channel::<ControlMessage>(8);
        let child_pid = Arc::new(AtomicU32::new(0));
        let child_pid_task = child_pid.clone();

        tokio::spawn(async move {
            run_daemon_loop(binary_path, config_dir, status_tx, &mut control_rx, child_pid_task).await;
        });

        Self {
            status_rx,
            control_tx,
            child_pid,
        }
    }

    pub async fn stop(&self) {
        self.control_tx.send(ControlMessage::Stop).await.ok();
    }

    /// Tell the daemon loop to stop restarting syncthing.  Non-blocking; safe
    /// to call from sync contexts.  Does not kill the running process.
    pub fn prevent_restart(&self) {
        self.control_tx.try_send(ControlMessage::Stop).ok();
    }

    /// Send SIGTERM to the syncthing process synchronously.  Used at app exit
    /// where we cannot await and drop machinery is bypassed by process::exit.
    pub fn kill_sync(&self) {
        // Stop the restart loop so a concurrent tokio thread cannot respawn
        // syncthing between the SIGTERM and process::exit.
        self.control_tx.try_send(ControlMessage::Stop).ok();

        let pid = self.child_pid.load(Ordering::SeqCst);
        if pid != 0 {
            #[cfg(unix)]
            {
                use nix::sys::signal::{kill, Signal};
                use nix::unistd::Pid;
                kill(Pid::from_raw(pid as i32), Signal::SIGTERM).ok();
            }
        }
    }

    #[allow(dead_code)] // will be wired to tray Restart action in future phases
    pub async fn restart(&self) {
        self.control_tx.send(ControlMessage::Restart).await.ok();
    }
}

async fn run_daemon_loop(
    binary_path: PathBuf,
    config_dir: PathBuf,
    status_tx: watch::Sender<DaemonStatus>,
    control_rx: &mut tokio::sync::mpsc::Receiver<ControlMessage>,
    child_pid: Arc<AtomicU32>,
) {
    let mut backoff_secs = 2u64;
    let _ = status_tx.send(DaemonStatus::Starting);

    loop {
        info!("Starting syncthing from {}", binary_path.display());

        let result = tokio::select! {
            res = spawn_syncthing(&binary_path, &config_dir, &status_tx, &child_pid) => res,
            msg = control_rx.recv() => {
                match msg {
                    Some(ControlMessage::Stop) | None => {
                        let _ = status_tx.send(DaemonStatus::Stopped);
                        return;
                    }
                    Some(ControlMessage::Restart) => {
                        let _ = status_tx.send(DaemonStatus::Restarting);
                        Ok(())
                    }
                }
            }
        };

        match result {
            Ok(()) => {
                warn!("syncthing exited unexpectedly, restarting in {backoff_secs}s");
            }
            Err(e) => {
                error!("syncthing error: {e}, restarting in {backoff_secs}s");
                let _ = status_tx.send(DaemonStatus::Failed(e.to_string()));
            }
        }

        let _ = status_tx.send(DaemonStatus::Restarting);
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)) => {}
            msg = control_rx.recv() => {
                if matches!(msg, Some(ControlMessage::Stop) | None) {
                    let _ = status_tx.send(DaemonStatus::Stopped);
                    return;
                }
            }
        }

        backoff_secs = (backoff_secs * 2).min(60);
        let _ = status_tx.send(DaemonStatus::Starting);
    }
}

async fn spawn_syncthing(
    binary_path: &Path,
    config_dir: &Path,
    status_tx: &watch::Sender<DaemonStatus>,
    child_pid: &Arc<AtomicU32>,
) -> Result<()> {
    let mut child = tokio::process::Command::new(binary_path)
        .arg("--no-browser")
        .arg("--no-restart")
        .arg("--home")
        .arg(config_dir)
        .env("STNOUPGRADE", "true")
        .kill_on_drop(true)
        .spawn()?;

    let pid = child.id().unwrap_or(0);
    child_pid.store(pid, Ordering::SeqCst);
    let _ = status_tx.send(DaemonStatus::Running { pid });
    info!("syncthing running as PID {pid}");

    child.wait().await?;
    child_pid.store(0, Ordering::SeqCst);
    Ok(())
}

/// Find the syncthing binary.
/// Prefers a binary bundled inside the .app, then falls back to PATH
/// (e.g. a Homebrew install).
pub fn find_binary() -> Option<PathBuf> {
    // 1. macOS app bundle: Contents/MacOS/../Resources/syncthing
    if let Ok(exe) = std::env::current_exe() {
        let bundle = exe
            .parent()
            .unwrap_or(Path::new("."))
            .join("../Resources/syncthing");
        if bundle.exists() {
            return Some(bundle.canonicalize().unwrap_or(bundle));
        }
    }

    // 2. PATH (Homebrew, system package manager, etc.)
    which_syncthing()
}

fn which_syncthing() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let candidate = dir.join("syncthing");
            candidate.is_file().then_some(candidate)
        })
    })
}
