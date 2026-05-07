mod common;
use common::TestApp;

use sm_tui::action::Action;

#[test]
fn test_sources_navigate_down() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "s1".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 2,
        label: "s2".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::Down);
    assert_eq!(ta.app.source_list_state.selected(), Some(1));
}

#[test]
fn test_sources_navigate_up() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "s1".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 2,
        label: "s2".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(1));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::Up);
    assert_eq!(ta.app.source_list_state.selected(), Some(0));
}

#[test]
fn test_sources_top_bottom() {
    let mut ta = TestApp::new();
    for i in 1..=5 {
        ta.app.project.sources.push(sm_tui::project::ProjectSource {
            source_id: i,
            label: format!("s{}", i),
            speaker_id: 1,
            path: String::new(),
            original_path: String::new(),
            video_path: None,
            duration_ms: 0,
            indexed: false,
            diarized: false,
        });
    }
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::Bottom);
    assert_eq!(ta.app.source_list_state.selected(), Some(4));
    ta.app.dispatch(Action::Top);
    assert_eq!(ta.app.source_list_state.selected(), Some(0));
}

#[test]
fn test_sources_back_closes_modal() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::Back);
    assert!(ta.app.modal.is_none());
}

#[test]
fn test_sources_add_source_opens_input() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("test");
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::AddSource);
    assert!(ta.app.input_state.active);
    assert_eq!(ta.app.input_state.prompt, "Audio file path:");
}

#[test]
fn test_sources_delete_source_confirm() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "s1".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::DeleteSource);
    assert!(ta.app.confirm_state.is_some());
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.project.sources.is_empty());
}

#[test]
fn test_sources_index_source_sends_cmd() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "s1".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::IndexSource);
    let cmds = ta.drain_cmds();
    assert!(!cmds.is_empty(), "Expected RunIndex command");
}

#[test]
fn test_sources_rename_source_input() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "original".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::RenameSource);
    assert!(ta.app.input_state.active);
    assert_eq!(ta.app.input_state.buffer, "original");
}

#[test]
fn test_sources_rename_source_confirm() {
    let mut ta = TestApp::new();
    ta.app.project.sources.push(sm_tui::project::ProjectSource {
        source_id: 1,
        label: "original".into(),
        speaker_id: 1,
        path: String::new(),
        original_path: String::new(),
        video_path: None,
        duration_ms: 0,
        indexed: false,
        diarized: false,
    });
    ta.app.source_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Sources);
    ta.app.dispatch(Action::RenameSource);
    ta.app.input_state.buffer = "renamed".into();
    ta.app.input_state.cursor = 7;
    ta.app.dispatch(Action::Confirm);
    assert_eq!(ta.app.project.sources[0].label, "renamed");
    assert!(!ta.app.input_state.active);
}

#[test]
fn test_speakers_navigate() {
    let mut ta = TestApp::new();
    ta.app
        .project
        .speakers
        .push(sm_tui::project::ProjectSpeaker {
            speaker_id: 1,
            label: "a".into(),
            ref_wav_path: None,
        });
    ta.app
        .project
        .speakers
        .push(sm_tui::project::ProjectSpeaker {
            speaker_id: 2,
            label: "b".into(),
            ref_wav_path: None,
        });
    ta.app.modal = Some(sm_tui::action::Modal::Speakers);
    ta.app.speaker_list_state.select(Some(0));
    ta.app.dispatch(Action::Down);
    assert_eq!(ta.app.speaker_list_state.selected(), Some(1));
}

#[test]
fn test_speakers_add_speaker_confirm() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Speakers);
    ta.app.dispatch(Action::AddSpeaker);
    assert!(ta.app.input_state.active);
    ta.app.input_state.buffer = "new_speaker".into();
    ta.app.input_state.cursor = 11;
    ta.app.dispatch(Action::Confirm);
    assert_eq!(ta.app.project.speakers.len(), 1);
    assert_eq!(ta.app.project.speakers[0].label, "new_speaker");
}

#[test]
fn test_speakers_delete_speaker_confirm() {
    let mut ta = TestApp::new();
    ta.app
        .project
        .speakers
        .push(sm_tui::project::ProjectSpeaker {
            speaker_id: 1,
            label: "a".into(),
            ref_wav_path: None,
        });
    ta.app.speaker_list_state.select(Some(0));
    ta.app.modal = Some(sm_tui::action::Modal::Speakers);
    ta.app.dispatch(Action::DeleteSpeaker);
    assert!(ta.app.confirm_state.is_some());
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.project.speakers.is_empty());
}

#[test]
fn test_speakers_back_closes() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Speakers);
    ta.app.dispatch(Action::Back);
    assert!(ta.app.modal.is_none());
}

#[test]
fn test_params_navigate() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.param_index = 0;
    ta.app.dispatch(Action::Down);
    assert_eq!(ta.app.param_index, 1);
    ta.app.dispatch(Action::Up);
    assert_eq!(ta.app.param_index, 0);
}

#[test]
fn test_params_decrease_lambda_dur() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.param_index = 0;
    ta.app.dispatch(Action::Decrease);
    assert!((ta.app.project.global_params.lambda_dur - 0.09).abs() < 0.001);
}

#[test]
fn test_params_increase_lambda_cut() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.param_index = 1;
    ta.app.dispatch(Action::Increase);
    assert!((ta.app.project.global_params.lambda_cut - 0.025).abs() < 0.001);
}

#[test]
fn test_params_decrease_n_candidates() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.param_index = 3;
    ta.app.dispatch(Action::Decrease);
    assert_eq!(ta.app.project.global_params.n_candidates, 4);
}

#[test]
fn test_params_reset() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.project.global_params.lambda_dur = 0.50;
    ta.app.project.global_params.n_candidates = 10;
    ta.app.dispatch(Action::ResetParams);
    assert!((ta.app.project.global_params.lambda_dur - 0.10).abs() < 0.001);
    assert_eq!(ta.app.project.global_params.n_candidates, 5);
}

#[test]
fn test_params_enter_closes() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Params);
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.modal.is_none());
}

#[test]
fn test_help_closes_on_any_key() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Help);
    ta.app.dispatch(Action::Up);
    assert!(ta.app.modal.is_none());
}

#[test]
fn test_export_closes_on_any_key() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Export);
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.modal.is_none());
}
