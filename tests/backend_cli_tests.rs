mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn backend_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SM_BACKEND_PATH") {
        if !path.is_empty() {
            let p = Path::new(&path);
            if p.join("pyproject.toml").exists() {
                return Some(p.to_path_buf());
            }
        }
    }
    let candidates = [
        "/home/louis/projets/sm2/project",
        "../project",
        ".",
    ];
    for c in &candidates {
        let p = Path::new(c);
        if p.join("pyproject.toml").exists() {
            return Some(p.to_path_buf());
        }
    }
    None
}

fn run_sm(backend: &Path, data_dir: &Path, args: &[&str]) -> Output {
    Command::new("uv")
        .args(["run", "python", "-m", "sm.cli"])
        .args(args)
        .env("SM_DATA_DIR", data_dir)
        .current_dir(backend)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .unwrap_or_else(|e| panic!("Failed to spawn sm.cli {}: {}", args.join(" "), e))
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn parse_last_json_line(stdout: &str) -> Option<serde_json::Value> {
    for line in stdout.lines().rev() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if let Ok(v) = serde_json::from_str(trimmed) {
                return Some(v);
            }
        }
    }
    None
}

fn assert_json_ok(output: &Output, label: &str) -> serde_json::Value {
    let stdout = stdout_of(output);
    let trimmed = stdout.trim();
    let json: serde_json::Value =
        serde_json::from_str(trimmed).unwrap_or_else(|e| {
            let stderr = stderr_of(output);
            panic!(
                "{} produced invalid JSON on stdout.\n\
                 Parse error: {}\n\
                 --- stdout (first 1000 chars) ---\n\
                 {}\n\
                 --- stderr (first 1000 chars) ---\n\
                 {}",
                label,
                e,
                &stdout[..1000.min(stdout.len())],
                &stderr[..1000.min(stderr.len())],
            );
        });
    let ok = json["ok"].as_bool().unwrap_or(false);
    if !ok {
        let code = json["code"].as_str().unwrap_or("");
        let error = json["error"].as_str().unwrap_or("");
        let stderr = stderr_of(output);
        panic!(
            "{} returned ok: false (code={}, error={})\n\
             --- stdout ---\n{}\n--- stderr ---\n{}",
            label,
            code,
            error,
            stdout,
            &stderr[..1000.min(stderr.len())],
        );
    }
    eprintln!(
        "  OK: {} ({} keys, status={})",
        label,
        json.as_object().map(|o| o.len()).unwrap_or(0),
        output.status,
    );
    json
}

fn assert_file_nonempty(path: &str, label: &str) {
    let p = Path::new(path);
    assert!(p.exists(), "{}: file not found: {}", label, path);
    let meta = std::fs::metadata(p).unwrap_or_else(|e| {
        panic!("{}: cannot stat {}: {}", label, path, e);
    });
    assert!(meta.len() > 0, "{}: file is empty: {}", label, path);
}

#[test]
fn test_speaker_list_json() {
    let backend = match backend_path() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not found");
            return;
        }
    };
    let data_dir = backend.join("sm_data");
    let output = run_sm(&backend, &data_dir, &["speaker", "--json", "list"]);
    let json = assert_json_ok(&output, "speaker list");
    assert!(json["speakers"].is_array(), "speakers must be an array");
}

#[test]
fn test_reconcile_json() {
    let backend = match backend_path() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not found");
            return;
        }
    };
    let data_dir = backend.join("sm_data");
    let output = run_sm(&backend, &data_dir, &["reconcile", "--json"]);
    let json = assert_json_ok(&output, "reconcile");
    assert!(json["mappings"].is_object(), "reconcile must return mappings");
    assert!(json["cluster_count"].is_number(), "must have cluster_count");
}

#[test]
fn test_synth_error_with_nonexistent_speaker() {
    let backend = match backend_path() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not found");
            return;
        }
    };
    let data_dir = backend.join("sm_data");
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "synth",
            "--speaker",
            "nonexistent_speaker_xyz",
            "--text",
            "hello",
            "--out",
            "/tmp/sm_test_nonexistent.wav",
            "--json",
        ],
    );
    let stdout = stdout_of(&output);
    let trimmed = stdout.trim();
    let json: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        let stderr = stderr_of(&output);
        panic!(
            "synth error test produced invalid JSON\nParse error: {}\nstdout: {}\nstderr: {}",
            e, stdout, stderr
        );
    });
    assert_eq!(json["ok"], false, "expected ok: false for nonexistent speaker");
    assert!(json["error"].is_string(), "must have error message");
    assert!(json["code"].is_string(), "must have error code");
}

#[test]
fn test_full_backend_pipeline() {
    let backend = match backend_path() {
        Some(b) => b,
        None => {
            eprintln!("Skipping: backend not found");
            return;
        }
    };

    let temp = std::env::temp_dir().join("sm-tui-test-pipeline");
    let _ = std::fs::create_dir_all(&temp);
    let data_dir = temp.join("sm_data");

    let url = "https://youtu.be/fslUZZ_i4DU";
    let speaker = "test_speaker";

    // -----------------------------------------------------------------------
    // 1. yt-ingest
    // -----------------------------------------------------------------------
    let output = run_sm(
        &backend,
        &data_dir,
        &["yt-ingest", "--url", url, "--speaker", speaker, "--json"],
    );
    let json = assert_json_ok(&output, "yt-ingest");
    let source_id = json["source_id"].as_i64().expect("yt-ingest: source_id");
    let sid_str = source_id.to_string();
    assert!(json["title"].is_string(), "yt-ingest: title");
    assert!(json["audio_path"].is_string(), "yt-ingest: audio_path");
    assert!(json["duration_ms"].as_i64().unwrap_or(0) > 0, "yt-ingest: duration_ms");
    let audio_ingest = json["audio_path"].as_str().unwrap();
    assert_file_nonempty(audio_ingest, "yt-ingest audio");

    // -----------------------------------------------------------------------
    // 2. index
    // -----------------------------------------------------------------------
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "index",
            "--source-id",
            &sid_str,
            "--speaker",
            speaker,
            "--json",
            "--progress",
        ],
    );
    let json = assert_json_ok(&output, "index");
    assert!(
        json["frames_indexed"].as_u64().unwrap_or(0) > 0,
        "index: must have indexed frames"
    );
    assert!(
        json["segments"].as_u64().unwrap_or(0) > 0,
        "index: must have segments"
    );

    // -----------------------------------------------------------------------
    // 3. clone
    // -----------------------------------------------------------------------
    let output = run_sm(
        &backend,
        &data_dir,
        &["clone", "--speaker", speaker, "--ref", audio_ingest, "--json"],
    );
    let json = assert_json_ok(&output, "clone");
    assert!(json["speaker_id"].is_number(), "clone: speaker_id");
    assert!(json["ref_wav_path"].is_string(), "clone: ref_wav_path");
    let ref_wav = json["ref_wav_path"].as_str().unwrap();
    assert_file_nonempty(ref_wav, "clone ref_wav");

    // -----------------------------------------------------------------------
    // 4. synth
    // -----------------------------------------------------------------------
    let tts_wav = temp.join("tts_out.wav");
    let tts_wav_str = tts_wav.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&tts_wav);
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "synth",
            "--speaker",
            speaker,
            "--text",
            "hello world",
            "--out",
            &tts_wav_str,
            "--n-candidates",
            "2",
            "--keep",
            "1",
            "--json",
            "--progress",
        ],
    );
    let json = assert_json_ok(&output, "synth");
    assert!(json["output"].is_string(), "synth: output path");
    assert!(json["duration_s"].as_f64().unwrap_or(0.0) > 0.0, "synth: duration_s");
    let candidates = json["candidates"].as_array().expect("synth: candidates array");
    assert!(!candidates.is_empty(), "synth: must have candidates");
    assert_file_nonempty(json["output"].as_str().unwrap(), "synth output");

    // -----------------------------------------------------------------------
    // 5. match
    // -----------------------------------------------------------------------
    let plan_path = temp.join("plan.json");
    let plan_path_str = plan_path.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&plan_path);
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "match",
            "--speaker",
            speaker,
            "--tts",
            &tts_wav_str,
            "--text",
            "hello world",
            "--out",
            &plan_path_str,
            "--json",
            "--progress",
        ],
    );
    let json = assert_json_ok(&output, "match");
    assert!(json["plan_path"].is_string(), "match: plan_path");
    assert!(json["n_spans"].as_u64().unwrap_or(0) > 0, "match: n_spans > 0");
    assert_file_nonempty(json["plan_path"].as_str().unwrap(), "match plan");

    // -----------------------------------------------------------------------
    // 6. render
    // -----------------------------------------------------------------------
    let out_wav = temp.join("out.wav");
    let out_wav_str = out_wav.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&out_wav);
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "render",
            "--plan",
            &plan_path_str,
            "--out",
            &out_wav_str,
            "--json",
        ],
    );
    let json = assert_json_ok(&output, "render");
    assert!(json["output"].is_string(), "render: output path");
    assert!(
        json["n_spans"].as_u64().unwrap_or(0) > 0,
        "render: n_spans > 0"
    );
    assert!(
        json["duration_s"].as_f64().unwrap_or(0.0) > 0.0,
        "render: duration_s"
    );
    assert_file_nonempty(json["output"].as_str().unwrap(), "render output");

    // -----------------------------------------------------------------------
    // 7. diarize (Nemo writes init logs to stdout; TUI uses last-line parsing)
    // -----------------------------------------------------------------------
    let output = run_sm(
        &backend,
        &data_dir,
        &["diarize", "--source-id", &sid_str, "--json"],
    );
    let json = parse_last_json_line(&stdout_of(&output)).unwrap_or_else(|| {
        panic!(
            "diarize: no valid JSON line found in stdout\nstdout:\n{}\nstderr:\n{}",
            stdout_of(&output),
            stderr_of(&output),
        )
    });
    assert!(json["ok"].as_bool().unwrap_or(false), "diarize: ok must be true\njson: {}", json);
    assert!(json["n_speakers"].as_u64().unwrap_or(0) > 0, "diarize: n_speakers > 0");
    assert!(json["n_segments"].as_u64().unwrap_or(0) > 0, "diarize: n_segments > 0");
    eprintln!("  OK: diarize (last-line) ({} keys)", json.as_object().map(|o| o.len()).unwrap_or(0));

    // -----------------------------------------------------------------------
    // 8. reconcile
    // -----------------------------------------------------------------------
    let output = run_sm(&backend, &data_dir, &["reconcile", "--json"]);
    let json = assert_json_ok(&output, "reconcile (pipeline)");
    assert!(json["mappings"].is_object(), "reconcile: mappings object");

    // -----------------------------------------------------------------------
    // 9. render-video
    // -----------------------------------------------------------------------
    let out_video = temp.join("out.mkv");
    let out_video_str = out_video.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&out_video);
    let output = run_sm(
        &backend,
        &data_dir,
        &[
            "render-video",
            "--plan",
            &plan_path_str,
            "--out",
            &out_video_str,
            "--json",
        ],
    );
    let json = assert_json_ok(&output, "render-video");
    assert!(json["output"].is_string(), "render-video: output path");
    assert!(
        json["n_spans"].as_u64().unwrap_or(0) > 0,
        "render-video: n_spans > 0"
    );
    assert_file_nonempty(json["output"].as_str().unwrap(), "render-video output");

    // -----------------------------------------------------------------------
    // 10. speaker list (on new data dir)
    // -----------------------------------------------------------------------
    let output = run_sm(&backend, &data_dir, &["speaker", "--json", "list"]);
    let json = assert_json_ok(&output, "speaker list (pipeline)");
    let speakers = json["speakers"].as_array().expect("speaker list: speakers array");
    assert!(!speakers.is_empty(), "must have at least one speaker");

    // -----------------------------------------------------------------------
    // 11. rename speaker
    // -----------------------------------------------------------------------
    let output = run_sm(
        &backend,
        &data_dir,
        &["speaker", "--json", "rename", speaker, "renamed_speaker"],
    );
    let json = assert_json_ok(&output, "speaker rename");
    assert_eq!(json["old_label"], speaker, "speaker rename: old_label");
    assert_eq!(json["new_label"], "renamed_speaker", "speaker rename: new_label");

    // Rename back
    let output = run_sm(
        &backend,
        &data_dir,
        &["speaker", "--json", "rename", "renamed_speaker", speaker],
    );
    assert_json_ok(&output, "speaker rename back");

    // -----------------------------------------------------------------------
    // Cleanup
    // -----------------------------------------------------------------------
    let _ = std::fs::remove_dir_all(&temp);
    eprintln!("Cleaned up {}", temp.display());
}
