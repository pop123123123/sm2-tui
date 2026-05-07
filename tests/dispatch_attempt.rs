mod common;
use common::TestApp;

use sm_tui::action::Action;
use sm_tui::project::{Attempt, AttemptStatus, CandidateInfo, StepStatus};

#[test]
fn test_tab_switches_to_sentences() {
    let mut ta = TestApp::new();
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::Tab);
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Sentences);
}

#[test]
fn test_shift_tab_switches_to_sentences() {
    let mut ta = TestApp::new();
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::ShiftTab);
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Sentences);
}

#[test]
fn test_next_attempt() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
        s.selected_attempt_idx = Some(0);
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::NextAttempt);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    assert_eq!(s.selected_attempt_idx, Some(1));
}

#[test]
fn test_prev_attempt() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::PrevAttempt);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    assert_eq!(s.selected_attempt_idx, Some(0));
}

#[test]
fn test_prev_attempt_at_0_stays() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::PrevAttempt);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    assert_eq!(s.selected_attempt_idx, Some(0));
}

#[test]
fn test_next_attempt_capped() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::NextAttempt);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    assert_eq!(s.selected_attempt_idx, Some(0));
}

#[test]
fn test_select_attempt_marks_selected() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::SelectAttempt);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert!(a.selected);
    assert!(ta.app.dirty);
}

#[test]
fn test_delete_attempt_confirm_dialog() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::DeleteAttempt);
    assert!(ta.app.confirm_state.is_some());
}

#[test]
fn test_delete_attempt_confirm() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
        s.selected_attempt_idx = Some(0);
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::DeleteAttempt);
    ta.app.dispatch(Action::Confirm);
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    assert_eq!(s.attempts.len(), 1);
    assert_eq!(s.attempts[0].id, "a2");
}

#[test]
fn test_use_candidate_updates_state_and_sends_match() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
        s.attempts.push(Attempt {
            id: "a1".into(),
            tts_wav: "/tmp/cand0.wav".into(),
            candidate_index: 0,
            plan_path: String::new(),
            output_wav: String::new(),
            lambda_dur: 0.10,
            lambda_cut: 0.02,
            lambda_contiguity: 0.01,
            n_candidates: 5,
            keep_candidates: 5,
            candidates: vec![
                CandidateInfo {
                    index: 0,
                    path: "/tmp/cand0.wav".into(),
                    cer: 0.1,
                    duration_s: 1.0,
                },
                CandidateInfo {
                    index: 1,
                    path: "/tmp/cand1.wav".into(),
                    cer: 0.2,
                    duration_s: 1.2,
                },
            ],
            status: AttemptStatus {
                synth: StepStatus::Done,
                ..Default::default()
            },
            error: None,
            metrics: None,
            selected: false,
        });
        s.selected_attempt_idx = Some(0);
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::UseCandidate(1));
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.candidate_index, 1);
    assert_eq!(a.tts_wav, "/tmp/cand1.wav");
    assert_eq!(a.status.match_, StepStatus::Running);
    assert_eq!(a.status.render, StepStatus::NotStarted);
    let cmds = ta.drain_cmds();
    assert!(!cmds.is_empty(), "Expected RunMatch command to be sent");
}

#[test]
fn test_use_candidate_out_of_range_noop() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    let sid = ta.app.selected_sentence_id().unwrap();
    if let Some(s) = ta.app.project.sentence_mut(&sid) {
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
            candidates: vec![CandidateInfo {
                index: 0,
                path: "/tmp/c0.wav".into(),
                cer: 0.1,
                duration_s: 1.0,
            }],
            status: AttemptStatus::default(),
            error: None,
            metrics: None,
            selected: false,
        });
        s.selected_attempt_idx = Some(0);
    }
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::UseCandidate(5));
    let sid = ta.app.selected_sentence_id().unwrap();
    let s = ta.app.project.sentence(&sid).unwrap();
    let a = s.selected_attempt().unwrap();
    assert_eq!(a.candidate_index, 0);
}
