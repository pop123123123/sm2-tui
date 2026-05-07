mod common;
use common::load_fixture;

#[test]
fn test_speaker_list_fixture_fields() {
    let v = load_fixture("speaker_list.json");
    assert_eq!(v["ok"], true);
    let speakers = v["speakers"].as_array().expect("speakers must be array");
    let first = &speakers[0];
    assert!(first["id"].is_number());
    assert!(first["label"].is_string());
    assert!(first["n_frames"].is_number());
}

#[test]
fn test_synth_done_fixture_fields() {
    let v = load_fixture("synth_done.json");
    assert_eq!(v["ok"], true);
    assert!(v["output"].is_string());
    assert!(v["duration_s"].is_number());
    let cands = v["candidates"]
        .as_array()
        .expect("candidates must be array");
    assert!(!cands.is_empty());
    let c = &cands[0];
    assert!(c["index"].is_number());
    assert!(c["path"].is_string());
    assert!(c["cer"].is_number());
    assert!(c["duration_s"].is_number());
}

#[test]
fn test_synth_done_single_fixture_fields() {
    let v = load_fixture("synth_done_single.json");
    assert_eq!(v["ok"], true);
    assert!(v["output"].is_string());
    assert!(v["duration_s"].is_number());
    assert!(v["candidates"].is_null());
}

#[test]
fn test_match_done_fixture_fields() {
    let v = load_fixture("match_done.json");
    assert_eq!(v["ok"], true);
    assert!(v["plan_path"].is_string());
    assert!(v["n_spans"].is_number());
    let spans = v["spans"].as_array().expect("spans must be array");
    assert!(!spans.is_empty());
    let sp = &spans[0];
    assert!(sp["source_id"].is_number());
    assert!(sp["start_ms"].is_number());
    assert!(sp["end_ms"].is_number());
}

#[test]
fn test_render_done_fixture_fields() {
    let v = load_fixture("render_done.json");
    assert_eq!(v["ok"], true);
    assert!(v["output"].is_string());
    assert!(v["n_spans"].is_number());
    let metrics = &v["metrics"];
    assert!(metrics["coverage"].is_number());
    assert!(metrics["silence_ratio"].is_number());
    assert!(metrics["wer"].is_number());
    assert!(metrics["speaker_cos"].is_number());
    assert!(metrics["tts_cos"].is_number());
    assert!(metrics["boundary_disc"].is_number());
    assert!(metrics["n_spans"].is_number());
    assert!(metrics["out_dur_s"].is_number());
}

#[test]
fn test_render_done_no_metrics_fixture() {
    let v = load_fixture("render_done_no_metrics.json");
    assert_eq!(v["ok"], true);
    assert!(v["output"].is_string());
    assert!(v["n_spans"].is_number());
    assert!(v["metrics"].is_null());
}

#[test]
fn test_synth_error_fixture_fields() {
    let v = load_fixture("synth_error.json");
    assert_eq!(v["ok"], false);
    assert!(v["error"].is_string());
    assert!(v["code"].is_string());
}

#[test]
fn test_yt_ingest_done_fixture_fields() {
    let v = load_fixture("yt_ingest_done.json");
    assert_eq!(v["ok"], true);
    assert!(v["source_id"].is_number());
    assert!(v["speaker_id"].is_number());
    assert!(v["title"].is_string());
    assert!(v["video_path"].is_string());
    assert!(v["audio_path"].is_string());
    assert!(v["duration_ms"].is_number());
}

#[test]
fn test_index_done_fixture_fields() {
    let v = load_fixture("index_done.json");
    assert_eq!(v["ok"], true);
    assert!(v["source_id"].is_number());
    assert!(v["frames_indexed"].is_number());
    assert!(v["segments"].is_number());
}

#[test]
fn test_task_progress_fixture_is_valid_json_lines() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("task_progress.json");
    let data = std::fs::read_to_string(&path).unwrap();
    for line in data.lines() {
        let v: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("Invalid JSON line: {}", e));
        assert!(v["event"].is_string());
        assert!(v["step"].is_string());
    }
}
