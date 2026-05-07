mod common;
use common::TestApp;

use sm_tui::project::{
    Attempt, AttemptStatus, GlobalParams, Metrics, Project, ProjectSource, ProjectSpeaker,
    Sentence, SentenceStatus, StepStatus,
};

#[test]
fn test_project_new_defaults() {
    let p = Project::new("test".into());
    assert_eq!(p.version, 1);
    assert_eq!(p.name, "test");
    assert!(p.backend_path.is_none());
    assert!(p.sources.is_empty());
    assert!(p.speakers.is_empty());
    assert!(p.sentences.is_empty());
    assert_eq!(p.global_params.lambda_dur, 0.10);
}

#[test]
fn test_project_roundtrip() {
    let mut p = Project::new("roundtrip".into());
    p.speakers.push(ProjectSpeaker {
        speaker_id: 1,
        label: "alice".into(),
        ref_wav_path: Some("/tmp/ref.wav".into()),
    });
    p.sources.push(ProjectSource {
        source_id: 1,
        label: "src1".into(),
        speaker_id: 1,
        path: "/tmp/audio.wav".into(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 5000,
        indexed: false,
        diarized: false,
    });
    let s = Sentence::new("hello world".into(), "alice".into());
    p.sentences.push(s);

    let tmp = std::env::temp_dir().join("sm_tui_test_roundtrip.json");
    p.save(&tmp).unwrap();
    let loaded = Project::load(&tmp).unwrap();
    let _ = std::fs::remove_file(&tmp);

    assert_eq!(loaded.version, p.version);
    assert_eq!(loaded.name, p.name);
    assert_eq!(loaded.speakers.len(), 1);
    assert_eq!(loaded.speakers[0].label, "alice");
    assert_eq!(loaded.sources.len(), 1);
    assert_eq!(loaded.sentences.len(), 1);
    assert_eq!(loaded.sentences[0].text, "hello world");
}

#[test]
fn test_global_params_defaults() {
    let p = GlobalParams::default();
    assert_eq!(p.lambda_dur, 0.10);
    assert_eq!(p.lambda_cut, 0.02);
    assert_eq!(p.lambda_contiguity, 0.01);
    assert_eq!(p.n_candidates, 5);
    assert_eq!(p.keep_candidates, 5);
    assert_eq!(p.crossfade_ms, 7);
}

#[test]
fn test_sentence_new() {
    let s = Sentence::new("bonjour le monde".into(), "nicolas".into());
    assert!(!s.id.is_empty());
    assert_eq!(s.text, "bonjour le monde");
    assert_eq!(s.speaker_label, "nicolas");
    assert!(s.target_speaker_label.is_none());
    assert!(s.attempts.is_empty());
    assert!(s.selected_attempt_idx.is_none());
}

#[test]
fn test_sentence_status_not_started_no_attempts() {
    let s = Sentence::new("hello".into(), "alice".into());
    assert_eq!(s.status_summary(), SentenceStatus::NotStarted);
}

#[test]
fn test_sentence_status_not_started_all_not_started() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::NotStarted);
}

#[test]
fn test_sentence_status_in_progress_synth_running() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus {
            synth: StepStatus::Running,
            ..Default::default()
        },
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::InProgress);
}

#[test]
fn test_sentence_status_in_progress_match_running() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus {
            match_: StepStatus::Running,
            ..Default::default()
        },
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::InProgress);
}

#[test]
fn test_sentence_status_done() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus {
            synth: StepStatus::Done,
            match_: StepStatus::Done,
            render: StepStatus::Done,
        },
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::Done);
}

#[test]
fn test_sentence_status_error_step() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus {
            synth: StepStatus::Error,
            ..Default::default()
        },
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::Error);
}

#[test]
fn test_sentence_status_error_from_error_field() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: Some(sm_tui::project::BackendError {
            code: "INTERNAL".into(),
            message: "boom".into(),
        }),
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(0);
    assert_eq!(s.status_summary(), SentenceStatus::Error);
}

#[test]
fn test_sentence_selected_attempt_by_idx() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: None,
        metrics: None,
        selected: false,
    });
    s.attempts.push(Attempt {
        id: "a2".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: None,
        metrics: None,
        selected: false,
    });
    s.selected_attempt_idx = Some(1);
    assert_eq!(s.selected_attempt().unwrap().id, "a2");
}

#[test]
fn test_sentence_selected_attempt_fallback_to_selected_flag() {
    let mut s = Sentence::new("hello".into(), "alice".into());
    s.attempts.push(Attempt {
        id: "a1".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: None,
        metrics: None,
        selected: false,
    });
    s.attempts.push(Attempt {
        id: "a2".into(),
        tts_wav: String::new(),
        candidate_index: 0,
        plan_path: String::new(),
        output_wav: String::new(),
        lambda_dur: 0.10,
        lambda_cut: 0.02,
        lambda_contiguity: 0.01,
        n_candidates: 5,
        keep_candidates: 5,
        candidates: Vec::new(),
        status: AttemptStatus::default(),
        error: None,
        metrics: None,
        selected: true,
    });
    s.selected_attempt_idx = None;
    assert_eq!(s.selected_attempt().unwrap().id, "a2");
}

#[test]
fn test_next_source_id() {
    let mut p = Project::new("test".into());
    assert_eq!(p.next_source_id(), 1);
    p.sources.push(ProjectSource {
        source_id: 5,
        label: "s5".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    assert_eq!(p.next_source_id(), 6);
}

#[test]
fn test_next_speaker_id() {
    let mut p = Project::new("test".into());
    assert_eq!(p.next_speaker_id(), 1);
    p.speakers.push(ProjectSpeaker {
        speaker_id: 3,
        label: "sp3".into(),
        ref_wav_path: None,
    });
    assert_eq!(p.next_speaker_id(), 4);
}

#[test]
fn test_metrics_all_fields() {
    let m = Metrics {
        coverage: 0.92,
        silence_ratio: 0.08,
        wer: 0.15,
        speaker_cos: 0.87,
        tts_cos: 0.91,
        boundary_disc: 2.3,
        n_spans: 12,
        out_dur_s: 2.85,
    };
    assert_eq!(m.n_spans, 12);
    assert!((m.coverage - 0.92).abs() < 0.001);
}

#[test]
fn test_empty_project_status_icons() {
    let app = TestApp::new();
    let empty = Sentence::new("".into(), "".into());
    assert_eq!(app.app.sentence_status_icon(&empty), "\u{25cb}");
}
