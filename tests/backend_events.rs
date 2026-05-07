mod common;
use common::TestApp;

use sm_tui::action::Action;
use sm_tui::backend::BackendEvent;
use sm_tui::project::StepStatus;

fn make_synth_result() -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "output": "/tmp/tts_test.wav",
        "duration_s": 2.45,
        "candidates": [
            {"index": 0, "path": "/tmp/tts_test.wav", "cer": 0.12, "duration_s": 2.45},
            {"index": 1, "path": "/tmp/tts_test_1.wav", "cer": 0.18, "duration_s": 2.51}
        ]
    })
}

fn make_match_result() -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "plan_path": "/tmp/plan_test.json",
        "n_spans": 12,
        "total_cost": 1.234
    })
}

fn make_render_result() -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "output": "/tmp/out_test.wav",
        "n_spans": 12,
        "duration_s": 2.85,
        "metrics": {
            "coverage": 0.92,
            "silence_ratio": 0.08,
            "wer": 0.15,
            "speaker_cos": 0.87,
            "tts_cos": 0.91,
            "boundary_disc": 2.3,
            "n_spans": 12,
            "out_dur_s": 2.85
        }
    })
}

fn make_render_no_metrics() -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "output": "/tmp/out_test.wav",
        "n_spans": 12,
        "duration_s": 2.85
    })
}

fn setup_sentence_with_running_task(ta: &mut TestApp) -> (String, String, u64) {
    ta.add_sentence_via_input("bonjour");
    let sid = ta.app.selected_sentence_id().unwrap();
    ta.app.focus = sm_tui::action::Focus::Sentences;
    ta.app.dispatch(Action::RunPipeline);
    let aid = {
        let s = ta.app.project.sentence(&sid).unwrap();
        s.selected_attempt().unwrap().id.clone()
    };
    let task_id = ta.app.next_task_id - 1;
    (sid, aid, task_id)
}

#[test]
fn test_synth_done_populates_candidates_and_sends_match() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    ta.drain_cmds();

    let result = make_synth_result();
    let ev = BackendEvent::TaskDone { task_id, result };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.synth, StepStatus::Done);
    assert_eq!(a.candidates.len(), 2);
    assert_eq!(a.candidate_index, 0);
    assert_eq!(a.tts_wav, "/tmp/tts_test.wav");
    assert!(ta.app.dirty);

    let cmds = ta.drain_cmds();
    assert!(
        !cmds.is_empty(),
        "Expected RunMatch to be sent after synth done"
    );
}

#[test]
fn test_synth_done_single_candidate() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    ta.drain_cmds();

    let result = serde_json::json!({
        "ok": true,
        "output": "/tmp/tts_single.wav",
        "duration_s": 1.0
    });
    let ev = BackendEvent::TaskDone { task_id, result };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.candidates.len(), 1);
    assert_eq!(a.candidates[0].index, 0);
    assert_eq!(a.candidates[0].path, "/tmp/tts_single.wav");
}

#[test]
fn test_synth_done_sorts_by_cer() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    ta.drain_cmds();

    let result = serde_json::json!({
        "ok": true,
        "output": "/tmp/tts.wav",
        "duration_s": 2.0,
        "candidates": [
            {"index": 0, "path": "/tmp/c0.wav", "cer": 0.50, "duration_s": 2.0},
            {"index": 1, "path": "/tmp/c1.wav", "cer": 0.10, "duration_s": 2.1},
            {"index": 2, "path": "/tmp/c2.wav", "cer": 0.30, "duration_s": 1.9}
        ]
    });
    let ev = BackendEvent::TaskDone { task_id, result };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.candidates[0].cer, 0.10);
    assert_eq!(a.candidates[1].cer, 0.30);
    assert_eq!(a.candidates[2].cer, 0.50);
    assert_eq!(a.candidate_index, 1);
}

#[test]
fn test_match_done_sets_plan_and_sends_render() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    ta.drain_cmds();

    let match_task_id = ta.app.next_task_id - 1;
    let match_result = make_match_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: match_task_id,
        result: match_result,
    });

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.match_, StepStatus::Done);
    assert_eq!(a.plan_path, "/tmp/plan_test.json");

    let cmds = ta.drain_cmds();
    assert!(
        !cmds.is_empty(),
        "Expected RunRender to be sent after match done"
    );
}

#[test]
fn test_render_done_sets_output_and_metrics() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    // synth
    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    ta.drain_cmds();
    // match
    let match_task_id = ta.app.next_task_id - 1;
    let match_result = make_match_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: match_task_id,
        result: match_result,
    });
    ta.drain_cmds();
    // render
    let render_task_id = ta.app.next_task_id - 1;
    let render_result = make_render_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: render_task_id,
        result: render_result,
    });

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.render, StepStatus::Done);
    assert_eq!(a.output_wav, "/tmp/out_test.wav");
    assert!(a.metrics.is_some());
    let m = a.metrics.as_ref().unwrap();
    assert!((m.coverage - 0.92).abs() < 0.001);
    assert_eq!(m.n_spans, 12);
}

#[test]
fn test_render_done_no_metrics_does_not_panic() {
    let mut ta = TestApp::new();
    let (sid, aid, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    ta.drain_cmds();
    let match_task_id = ta.app.next_task_id - 1;
    let match_result = make_match_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: match_task_id,
        result: match_result,
    });
    ta.drain_cmds();
    let render_task_id = ta.app.next_task_id - 1;
    let render_result = make_render_no_metrics();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: render_task_id,
        result: render_result,
    });

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.render, StepStatus::Done);
    assert!(a.metrics.is_none());
}

#[test]
fn test_task_error_synth() {
    let mut ta = TestApp::new();
    let (sid, _, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let ev = BackendEvent::TaskError {
        task_id,
        code: "NO_REF_CLIP".into(),
        message: "No reference clip".into(),
    };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.synth, StepStatus::Error);
    assert!(a.error.is_some());
    assert_eq!(a.error.as_ref().unwrap().message, "No reference clip");
}

#[test]
fn test_task_error_match() {
    let mut ta = TestApp::new();
    let (sid, _, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    // complete synth first
    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    ta.drain_cmds();
    let match_task_id = ta.app.next_task_id - 1;
    let ev = BackendEvent::TaskError {
        task_id: match_task_id,
        code: "DP_NO_COVERAGE".into(),
        message: "Matching failed".into(),
    };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.synth, StepStatus::Done);
    assert_eq!(a.status.match_, StepStatus::Error);
    assert!(a.error.is_some());
}

#[test]
fn test_task_error_render() {
    let mut ta = TestApp::new();
    let (sid, _, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    ta.drain_cmds();
    let match_task_id = ta.app.next_task_id - 1;
    let match_result = make_match_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: match_task_id,
        result: match_result,
    });
    ta.drain_cmds();
    let render_task_id = ta.app.next_task_id - 1;
    let ev = BackendEvent::TaskError {
        task_id: render_task_id,
        code: "EMPTY_PLAN".into(),
        message: "Empty plan".into(),
    };
    ta.inject_event(ev);

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.render, StepStatus::Error);
}

#[test]
fn test_task_cancelled() {
    let mut ta = TestApp::new();
    let (sid, _, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let ev = BackendEvent::TaskCancelled { task_id };
    ta.inject_event(ev);

    assert!(ta.app.progress.is_none());
}

#[test]
fn test_ingest_done_adds_source() {
    let mut ta = TestApp::new();
    let task_id = ta.app.alloc_task_id();
    ta.app.active_tasks.insert(
        task_id,
        sm_tui::app::ActiveTask {
            sentence_id: None,
            attempt_id: None,
            step: "yt_ingest".into(),
        },
    );
    let result = serde_json::json!({
        "ok": true,
        "source_id": 99,
        "speaker_id": 1,
        "title": "My Video",
        "audio_path": "/tmp/audio.wav",
        "video_path": "/tmp/video.mkv",
        "duration_ms": 300000
    });
    let ev = BackendEvent::TaskDone { task_id, result };
    ta.inject_event(ev);

    assert_eq!(ta.app.project.sources.len(), 1);
    assert_eq!(ta.app.project.sources[0].label, "My Video");
    assert_eq!(ta.app.project.sources[0].source_id, 99);
    assert_eq!(ta.app.project.sources[0].speaker_id, 1);
}

#[test]
fn test_index_done_sets_indexed_flag() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 42,
        label: "s42".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    let task_id = ta.app.alloc_task_id();
    ta.app.active_tasks.insert(
        task_id,
        sm_tui::app::ActiveTask {
            sentence_id: None,
            attempt_id: None,
            step: "index".into(),
        },
    );
    let result = serde_json::json!({
        "ok": true,
        "source_id": 42,
        "frames_indexed": 5000
    });
    let ev = BackendEvent::TaskDone { task_id, result };
    ta.inject_event(ev);

    assert!(ta.app.project.sources[0].indexed);
    assert!(ta.app.flash.is_some());
}

#[test]
fn test_full_pipeline_chain_cascade() {
    let mut ta = TestApp::new();
    let (sid, _, task_id) = setup_sentence_with_running_task(&mut ta);
    let _ = ta.drain_cmds();

    let synth_result = make_synth_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id,
        result: synth_result,
    });
    let cmds_after_synth = ta.drain_cmds();
    assert!(!cmds_after_synth.is_empty(), "RunMatch should be sent");
    let match_task_id = ta.app.next_task_id - 1;

    let match_result = make_match_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: match_task_id,
        result: match_result,
    });
    let cmds_after_match = ta.drain_cmds();
    assert!(!cmds_after_match.is_empty(), "RunRender should be sent");
    let render_task_id = ta.app.next_task_id - 1;

    let render_result = make_render_result();
    ta.inject_event(BackendEvent::TaskDone {
        task_id: render_task_id,
        result: render_result,
    });
    let cmds_after_render = ta.drain_cmds();
    assert!(
        cmds_after_render.is_empty(),
        "No more commands after render"
    );

    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.status.synth, StepStatus::Done);
    assert_eq!(a.status.match_, StepStatus::Done);
    assert_eq!(a.status.render, StepStatus::Done);
    assert!(a.metrics.is_some());
}
