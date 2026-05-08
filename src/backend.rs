use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use serde_json;
use tokio::io::AsyncBufReadExt;
use tokio::sync::mpsc;

/// Commands sent from the UI thread to the background task runner
#[derive(Debug)]
pub enum BackendCmd {
    RunSynth {
        task_id: u64,
        sentence_id: String,
        attempt_id: String,
        text: String,
        speaker_label: String,
        out_wav: String,
        n_candidates: u32,
        keep_candidates: u32,
    },
    RunMatch {
        task_id: u64,
        sentence_id: String,
        attempt_id: String,
        speaker_label: String,
        tts_wav: String,
        text: String,
        plan_out: String,
        lambda_dur: f64,
        lambda_cut: f64,
        lambda_contiguity: f64,
        target_speaker_label: Option<String>,
    },
    RunRender {
        task_id: u64,
        sentence_id: String,
        attempt_id: String,
        plan_path: String,
        out_wav: String,
        crossfade_ms: u32,
    },
    RunIndex {
        task_id: u64,
        source_id: i64,
        speaker_label: String,
    },
    RunClone {
        task_id: u64,
        speaker_label: String,
        ref_wav: Option<String>,
    },
    RunIngest {
        task_id: u64,
        audio_path: String,
        speaker_label: String,
        source_id: Option<i64>,
    },
    RunYtIngest {
        task_id: u64,
        url: String,
        speaker_label: String,
        source_id: Option<i64>,
    },
    RunDiarize {
        task_id: u64,
        source_id: i64,
    },
    RunReconcile {
        task_id: u64,
    },
    RunRenderVideo {
        task_id: u64,
        plan_path: String,
        out_video: String,
    },
    Cancel {
        task_id: u64,
    },
}

/// Events sent from the background task runner to the UI thread
#[derive(Debug)]
pub enum BackendEvent {
    TaskStarted {
        task_id: u64,
        step: String,
    },
    Progress {
        task_id: u64,
        step: String,
        percent: f64,
        label: String,
    },
    TaskDone {
        task_id: u64,
        result: serde_json::Value,
    },
    TaskError {
        task_id: u64,
        code: String,
        message: String,
    },
    TaskCancelled {
        task_id: u64,
    },
}

/// The backend runner — wraps the Python CLI
pub struct Backend {
    pub backend_path: PathBuf,
    pub data_dir: PathBuf,
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    event_rx: mpsc::UnboundedReceiver<BackendEvent>,
}

impl Backend {
    /// Create a new backend. Spawn the background tokio task that listens on cmd_rx.
    /// Returns the Backend instance and a sender for enqueuing commands from the UI.
    pub fn new(
        backend_path: PathBuf,
        data_dir: PathBuf,
    ) -> (Self, mpsc::UnboundedSender<BackendCmd>) {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<BackendCmd>();
        let (event_tx, event_rx) = mpsc::unbounded_channel::<BackendEvent>();

        let ui_cmd_tx = cmd_tx.clone();
        let path = backend_path.clone();
        let dir = data_dir.clone();

        tokio::spawn(async move {
            run_backend_loop(cmd_rx, event_tx, path, dir).await;
        });

        (
            Backend {
                backend_path,
                data_dir,
                cmd_tx,
                event_rx,
            },
            ui_cmd_tx,
        )
    }

    /// Poll for events (non-blocking, called from the UI thread)
    pub fn try_recv(&mut self) -> Option<BackendEvent> {
        match self.event_rx.try_recv() {
            Ok(event) => Some(event),
            Err(_) => None,
        }
    }

    #[allow(dead_code)]
    pub fn new_test() -> (
        Self,
        mpsc::UnboundedSender<BackendCmd>,
        mpsc::UnboundedReceiver<BackendCmd>,
        mpsc::UnboundedSender<BackendEvent>,
    ) {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<BackendCmd>();
        let (event_tx, event_rx) = mpsc::unbounded_channel::<BackendEvent>();
        let ui_cmd_tx = cmd_tx.clone();
        (
            Backend {
                backend_path: PathBuf::from("/tmp/sm-test"),
                data_dir: PathBuf::from("/tmp/sm-test/data"),
                cmd_tx,
                event_rx,
            },
            ui_cmd_tx,
            cmd_rx,
            event_tx,
        )
    }
}

// ---------------------------------------------------------------------------
// Background loop
// ---------------------------------------------------------------------------

async fn run_backend_loop(
    mut cmd_rx: mpsc::UnboundedReceiver<BackendCmd>,
    event_tx: mpsc::UnboundedSender<BackendEvent>,
    backend_path: PathBuf,
    data_dir: PathBuf,
) {
    let mut active_tasks: HashMap<u64, tokio::task::JoinHandle<()>> = HashMap::new();

    while let Some(cmd) = cmd_rx.recv().await {
        match cmd {
            BackendCmd::Cancel { task_id } => {
                if let Some(handle) = active_tasks.remove(&task_id) {
                    handle.abort();
                    let _ = event_tx.send(BackendEvent::TaskCancelled { task_id });
                }
            }
            other => {
                let task_id = extract_task_id(&other);
                let tx = event_tx.clone();
                let bp = backend_path.clone();
                let dd = data_dir.clone();

                let handle = tokio::spawn(async move {
                    let result = match other {
                        BackendCmd::RunSynth {
                            task_id,
                            text,
                            speaker_label,
                            out_wav,
                            n_candidates,
                            keep_candidates,
                            ..
                        } => {
                            let n_candidates_s = n_candidates.to_string();
                            let keep_candidates_s = keep_candidates.to_string();
                            let args = vec![
                                "synth",
                                "--speaker",
                                &speaker_label,
                                "--text",
                                &text,
                                "--out",
                                &out_wav,
                                "--n-candidates",
                                &n_candidates_s,
                                "--keep",
                                &keep_candidates_s,
                                "--json",
                                "--progress",
                            ];
                            run_command(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunMatch {
                            task_id,
                            speaker_label,
                            tts_wav,
                            text,
                            plan_out,
                            lambda_dur,
                            lambda_cut,
                            lambda_contiguity,
                            target_speaker_label,
                            ..
                        } => {
                            let lambda_dur_s = lambda_dur.to_string();
                            let lambda_cut_s = lambda_cut.to_string();
                            let lambda_contiguity_s = lambda_contiguity.to_string();
                            let mut args = vec![
                                "match",
                                "--speaker",
                                &speaker_label,
                                "--tts",
                                &tts_wav,
                                "--text",
                                &text,
                                "--out",
                                &plan_out,
                                "--lambda-dur",
                                &lambda_dur_s,
                                "--lambda-cut",
                                &lambda_cut_s,
                                "--lambda-contiguity",
                                &lambda_contiguity_s,
                                "--json",
                                "--progress",
                            ];
                            if let Some(ref target) = target_speaker_label {
                                args.push("--target-speaker");
                                args.push(target);
                            }
                            run_command(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunRender {
                            task_id,
                            plan_path,
                            out_wav,
                            crossfade_ms,
                            ..
                        } => {
                            if crossfade_ms > 0 {
                                let cf = crossfade_ms.to_string();
                                let args = vec![
                                    "render", "--plan", &plan_path, "--out", &out_wav,
                                    // "--crossfade", &cf,
                                     "--json",
                                ];
                                run_command_no_progress(&bp, &dd, task_id, &args, &tx).await
                            } else {
                                let args = vec![
                                    "render", "--plan", &plan_path, "--out", &out_wav, "--json",
                                ];
                                run_command_no_progress(&bp, &dd, task_id, &args, &tx).await
                            }
                        }
                        BackendCmd::RunIndex {
                            task_id,
                            source_id,
                            speaker_label,
                        } => {
                            let source_id_s = source_id.to_string();
                            let args = vec![
                                "index",
                                "--source-id",
                                &source_id_s,
                                "--speaker",
                                &speaker_label,
                                "--json",
                                "--progress",
                            ];
                            run_command(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunClone {
                            task_id,
                            speaker_label,
                            ref_wav,
                        } => {
                            let mut args = vec!["clone", "--speaker", &speaker_label, "--json"];
                            if let Some(ref r) = ref_wav {
                                args.push("--ref");
                                args.push(r);
                            }
                            run_command_no_progress(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunIngest {
                            task_id,
                            audio_path,
                            speaker_label,
                            source_id,
                        } => {
                            run_ingest(
                                &bp,
                                &dd,
                                task_id,
                                &audio_path,
                                &speaker_label,
                                source_id,
                                &tx,
                            )
                            .await
                        }
                        BackendCmd::RunYtIngest {
                            task_id,
                            url,
                            speaker_label,
                            source_id,
                        } => {
                            run_yt_ingest(&bp, &dd, task_id, &url, &speaker_label, source_id, &tx)
                                .await
                        }
                        BackendCmd::RunDiarize { task_id, source_id } => {
                            let source_id_s = source_id.to_string();
                            let args = vec![
                                "diarize",
                                "--source-id",
                                &source_id_s,
                                "--auto-reconcile",
                                "--json",
                            ];
                            run_command(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunReconcile { task_id } => {
                            let args = vec!["reconcile", "--json"];
                            run_command_no_progress(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::RunRenderVideo {
                            task_id,
                            plan_path,
                            out_video,
                        } => {
                            let args = vec![
                                "render-video",
                                "--plan",
                                &plan_path,
                                "--out",
                                &out_video,
                                "--json",
                            ];
                            run_command_no_progress(&bp, &dd, task_id, &args, &tx).await
                        }
                        BackendCmd::Cancel { .. } => {
                            unreachable!("Cancel handled in outer match")
                        }
                    };

                    if let Err(e) = result {
                        let _ = tx.send(BackendEvent::TaskError {
                            task_id,
                            code: "INTERNAL".into(),
                            message: e.to_string(),
                        });
                    }
                });

                active_tasks.insert(task_id, handle);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// extract_task_id helper
// ---------------------------------------------------------------------------

fn extract_task_id(cmd: &BackendCmd) -> u64 {
    match cmd {
        BackendCmd::RunSynth { task_id, .. } => *task_id,
        BackendCmd::RunMatch { task_id, .. } => *task_id,
        BackendCmd::RunRender { task_id, .. } => *task_id,
        BackendCmd::RunIndex { task_id, .. } => *task_id,
        BackendCmd::RunClone { task_id, .. } => *task_id,
        BackendCmd::RunIngest { task_id, .. } => *task_id,
        BackendCmd::RunYtIngest { task_id, .. } => *task_id,
        BackendCmd::RunDiarize { task_id, .. } => *task_id,
        BackendCmd::RunReconcile { task_id, .. } => *task_id,
        BackendCmd::RunRenderVideo { task_id, .. } => *task_id,
        BackendCmd::Cancel { task_id, .. } => *task_id,
    }
}

// ---------------------------------------------------------------------------
// Subprocess runners
// ---------------------------------------------------------------------------

/// Run a command that emits `--progress` events on stderr (synth, match, index).
async fn run_command(
    backend_path: &PathBuf,
    data_dir: &PathBuf,
    task_id: u64,
    args: &[&str],
    event_tx: &mpsc::UnboundedSender<BackendEvent>,
) -> Result<()> {
    let mut cmd = tokio::process::Command::new("uv");
    cmd.args(["run", "python", "-m", "sm.cli"]);
    cmd.args(args);
    cmd.env("SM_DATA_DIR", data_dir);
    cmd.current_dir(backend_path);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    cmd.kill_on_drop(true);

    let mut child = cmd.spawn()?;

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    // Read stdout to completion (single JSON line at end)
    let stdout_handle = tokio::spawn(async move {
        let reader = tokio::io::BufReader::new(stdout);
        let mut lines = reader.lines();
        let mut result = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            if !result.is_empty() && serde_json::from_str::<serde_json::Value>(&line).is_ok() {
                eprintln!(
                    "WARNING: run_command stdout: prior JSON line overwritten by new valid JSON line"
                );
            }
            result = line;
        }
        result
    });

    // Read stderr line-by-line (progress events)
    let tx = event_tx.clone();
    let stderr_handle = tokio::spawn(async move {
        let reader = tokio::io::BufReader::new(stderr);
        let mut lines = reader.lines();
        let mut last_stderr_line = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Ok(event) = serde_json::from_str::<serde_json::Value>(&line) {
                let event_type = event["event"].as_str().unwrap_or("");
                let step = event["step"].as_str().unwrap_or("");
                match event_type {
                    "start" => {
                        let _ = tx.send(BackendEvent::TaskStarted {
                            task_id,
                            step: step.to_string(),
                        });
                    }
                    "progress" => {
                        let current = event["current"].as_u64().map(|v| v as f64);
                        let total = event["total"].as_u64().map(|v| v as f64);
                        let percent = match (current, total) {
                            (Some(c), Some(t)) if t > 0.0 => (c / t) * 100.0,
                            _ => 0.0,
                        };
                        let label = format!(
                            "{} {}/{}",
                            step,
                            current.map(|c| c.to_string()).unwrap_or_default(),
                            total.map(|t| t.to_string()).unwrap_or_default()
                        );
                        let _ = tx.send(BackendEvent::Progress {
                            task_id,
                            step: step.to_string(),
                            percent,
                            label,
                        });
                    }
                    "done" => {
                        let _ = tx.send(BackendEvent::Progress {
                            task_id,
                            step: step.to_string(),
                            percent: 100.0,
                            label: "done".to_string(),
                        });
                    }
                    _ => {}
                }
            } else {
                last_stderr_line = line;
            }
        }
        last_stderr_line
    });

    // Wait for completion
    let status = child.wait().await?;
    let last_stderr = stderr_handle.await.unwrap_or_default();
    let stdout_result = stdout_handle.await?;

    if status.success() {
        let parsed: serde_json::Value = serde_json::from_str(&stdout_result).unwrap_or(
            serde_json::json!({"ok": false, "error": "Invalid JSON output", "code": "INTERNAL"}),
        );

        if parsed.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let _ = event_tx.send(BackendEvent::TaskDone {
                task_id,
                result: parsed,
            });
        } else {
            let code = parsed["code"].as_str().unwrap_or("INTERNAL").to_string();
            let message = parsed["error"]
                .as_str()
                .unwrap_or("Unknown error")
                .to_string();
            let _ = event_tx.send(BackendEvent::TaskError {
                task_id,
                code,
                message,
            });
        }
    } else {
        let parsed: serde_json::Value = serde_json::from_str(&stdout_result).unwrap_or(
            serde_json::json!({"ok": false, "error": "", "code": "INTERNAL"}),
        );
        let detail = parsed["error"].as_str().unwrap_or("");
        let mut msg = format!("Process exited with status: {}", status);
        if !detail.is_empty() {
            msg = format!("{} — {}", msg, detail);
        }
        if !last_stderr.is_empty() {
            msg = format!("{} [stderr: {}]", msg, last_stderr);
        }
        let _ = event_tx.send(BackendEvent::TaskError {
            task_id,
            code: "INTERNAL".to_string(),
            message: msg,
        });
    }

    Ok(())
}

/// Run a quick command that does not emit `--progress` (render, clone, diarize, etc.).
async fn run_command_no_progress(
    backend_path: &PathBuf,
    data_dir: &PathBuf,
    task_id: u64,
    args: &[&str],
    event_tx: &mpsc::UnboundedSender<BackendEvent>,
) -> Result<()> {
    let mut cmd = tokio::process::Command::new("uv");
    cmd.args(["run", "python", "-m", "sm.cli"]);
    cmd.args(args);
    cmd.env("SM_DATA_DIR", data_dir);
    cmd.current_dir(backend_path);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    cmd.kill_on_drop(true);

    let child = cmd.spawn()?;
    let output = child.wait_with_output().await?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap_or(
            serde_json::json!({"ok": false, "error": "Invalid JSON output", "code": "INTERNAL"}),
        );

        if parsed.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let _ = event_tx.send(BackendEvent::TaskDone {
                task_id,
                result: parsed,
            });
        } else {
            let code = parsed["code"].as_str().unwrap_or("INTERNAL").to_string();
            let message = parsed["error"]
                .as_str()
                .unwrap_or("Unknown error")
                .to_string();
            let _ = event_tx.send(BackendEvent::TaskError {
                task_id,
                code,
                message,
            });
        }
    } else {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap_or_default();
        let detail = parsed["error"].as_str().unwrap_or("");
        let mut msg = stderr.trim().to_string();
        if msg.is_empty() && !detail.is_empty() {
            msg = detail.to_string();
        }
        if msg.is_empty() {
            msg = format!("Process exited with status: {}", output.status);
        }
        let _ = event_tx.send(BackendEvent::TaskError {
            task_id,
            code: "INTERNAL".to_string(),
            message: msg,
        });
    }

    Ok(())
}

/// Helper for `RunIngest` — handles the optional `--source-id` flag.
async fn run_ingest(
    backend_path: &PathBuf,
    data_dir: &PathBuf,
    task_id: u64,
    audio_path: &str,
    speaker_label: &str,
    source_id: Option<i64>,
    event_tx: &mpsc::UnboundedSender<BackendEvent>,
) -> Result<()> {
    let mut args: Vec<String> = vec![
        "ingest".to_string(),
        audio_path.to_string(),
        "--speaker".to_string(),
        speaker_label.to_string(),
        "--json".to_string(),
    ];
    if let Some(sid) = source_id {
        args.push("--source-id".to_string());
        args.push(sid.to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_command_no_progress(backend_path, data_dir, task_id, &arg_refs, event_tx).await
}

/// Helper for `RunYtIngest` — handles the optional `--source-id` flag.
async fn run_yt_ingest(
    backend_path: &PathBuf,
    data_dir: &PathBuf,
    task_id: u64,
    url: &str,
    speaker_label: &str,
    source_id: Option<i64>,
    event_tx: &mpsc::UnboundedSender<BackendEvent>,
) -> Result<()> {
    let mut args: Vec<String> = vec![
        "yt-ingest".to_string(),
        "--url".to_string(),
        url.to_string(),
        "--speaker".to_string(),
        speaker_label.to_string(),
        "--json".to_string(),
    ];
    if let Some(sid) = source_id {
        args.push("--source-id".to_string());
        args.push(sid.to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_command_no_progress(backend_path, data_dir, task_id, &arg_refs, event_tx).await
}
