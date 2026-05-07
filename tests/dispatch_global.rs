mod common;
use common::TestApp;

use sm_tui::action::Action;
use sm_tui::app::{ConfirmAction, ConfirmDialog};

#[test]
fn test_noop() {
    let mut ta = TestApp::new();
    ta.app.dispatch(Action::Noop);
    assert!(!ta.app.should_quit);
}

#[test]
fn test_quit_clean() {
    let mut ta = TestApp::new();
    ta.app.dispatch(Action::Quit);
    assert!(ta.app.should_quit);
    assert!(ta.app.confirm_state.is_none());
}

#[test]
fn test_quit_dirty_shows_confirm() {
    let mut ta = TestApp::new();
    ta.app.dirty = true;
    ta.app.dispatch(Action::Quit);
    assert!(!ta.app.should_quit);
    assert!(ta.app.confirm_state.is_some());
    assert_eq!(
        ta.app.confirm_state.as_ref().unwrap().message,
        "Unsaved changes. Quit anyway?"
    );
}

#[test]
fn test_quit_dirty_confirm() {
    let mut ta = TestApp::new();
    ta.app.dirty = true;
    ta.app.dispatch(Action::Quit);
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.should_quit);
    assert!(ta.app.confirm_state.is_none());
}

#[test]
fn test_quit_dirty_cancel() {
    let mut ta = TestApp::new();
    ta.app.dirty = true;
    ta.app.dispatch(Action::Quit);
    ta.app.dispatch(Action::Cancel);
    assert!(!ta.app.should_quit);
    assert!(ta.app.confirm_state.is_none());
}

#[test]
fn test_open_help() {
    let mut ta = TestApp::new();
    ta.app.dispatch(Action::OpenHelp);
    assert!(ta.app.modal.is_some());
}

#[test]
fn test_close_modal_with_back() {
    let mut ta = TestApp::new();
    ta.app.modal = Some(sm_tui::action::Modal::Help);
    ta.app.dispatch(Action::Back);
    assert!(ta.app.modal.is_none());
}

#[test]
fn test_confirm_dialog_blocks_other_actions() {
    let mut ta = TestApp::new();
    ta.app.confirm_state = Some(ConfirmDialog {
        message: "test".into(),
        action: ConfirmAction::Quit,
    });
    ta.app.dispatch(Action::Up);
    assert!(ta.app.confirm_state.is_some());
}

#[test]
fn test_confirm_dialog_confirm() {
    let mut ta = TestApp::new();
    ta.app.confirm_state = Some(ConfirmDialog {
        message: "test".into(),
        action: ConfirmAction::Quit,
    });
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.should_quit);
    assert!(ta.app.confirm_state.is_none());
}

#[test]
fn test_confirm_dialog_cancel() {
    let mut ta = TestApp::new();
    ta.app.confirm_state = Some(ConfirmDialog {
        message: "test".into(),
        action: ConfirmAction::Quit,
    });
    ta.app.dispatch(Action::Cancel);
    assert!(ta.app.confirm_state.is_none());
    assert!(!ta.app.should_quit);
}

#[test]
fn test_input_active_enter_confirms() {
    let mut ta = TestApp::new();
    ta.app.input_state = sm_tui::app::InputState {
        active: true,
        prompt: "test".into(),
        buffer: "test".into(),
        cursor: 4,
        action: sm_tui::app::InputAction::AddSpeaker,
    };
    ta.app.dispatch(Action::Confirm);
    assert!(!ta.app.input_state.active);
    assert_eq!(ta.app.project.speakers.len(), 1);
}

#[test]
fn test_input_active_esc_cancels() {
    let mut ta = TestApp::new();
    ta.app.input_state = sm_tui::app::InputState {
        active: true,
        prompt: "test".into(),
        buffer: "hello".into(),
        cursor: 5,
        action: sm_tui::app::InputAction::AddSentence,
    };
    ta.app.dispatch(Action::Back);
    assert!(!ta.app.input_state.active);
    assert!(ta.app.project.sentences.is_empty());
}

#[test]
fn test_input_active_non_global_key_cancels_then_redispatches() {
    let mut ta = TestApp::new();
    ta.app.input_state = sm_tui::app::InputState {
        active: true,
        prompt: "test".into(),
        buffer: "hello".into(),
        cursor: 5,
        action: sm_tui::app::InputAction::AddSentence,
    };
    ta.app.dispatch(Action::Down);
    assert!(!ta.app.input_state.active);
}

#[test]
fn test_focus_sentences_routes() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    ta.app.dispatch(Action::Down);
    assert!(ta.app.selected_sentence_idx().is_some());
}

#[test]
fn test_focus_attempt_routes() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::Tab);
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Sentences);
}

#[test]
fn test_new_project_clean() {
    let mut ta = TestApp::new();
    ta.app
        .project
        .sentences
        .push(sm_tui::project::Sentence::new(
            "hello".into(),
            "default".into(),
        ));
    ta.app.project.name = "old".into();
    assert_eq!(ta.app.project.sentences.len(), 1);
    assert!(!ta.app.dirty);
    ta.app.dispatch(Action::NewProject);
    assert_eq!(ta.app.project.sentences.len(), 0);
    assert!(!ta.app.dirty);
    assert!(ta.app.project_path.is_none());
}

#[test]
fn test_new_project_dirty_shows_confirm() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    ta.app.dirty = true;
    ta.app.dispatch(Action::NewProject);
    assert!(ta.app.confirm_state.is_some());
    assert!(!ta.app.project.sentences.is_empty());
    ta.app.dispatch(Action::Confirm);
    assert!(ta.app.project.sentences.is_empty());
}

#[test]
fn test_global_keys_work_in_any_focus() {
    let mut ta = TestApp::new();
    ta.app.focus = sm_tui::action::Focus::Attempt;
    ta.app.dispatch(Action::OpenHelp);
    assert!(ta.app.modal.is_some());
    ta.app.modal = None;
    ta.app.dispatch(Action::OpenSources);
    assert!(ta.app.modal.is_some());
}

#[test]
fn test_back_close_modal_only_when_modal_open() {
    let mut ta = TestApp::new();
    ta.app.modal = None;
    ta.app
        .project
        .sentences
        .push(sm_tui::project::Sentence::new(
            "test".into(),
            "default".into(),
        ));
    let sentences_len_before = ta.app.project.sentences.len();
    ta.app.dispatch(Action::Back);
    assert_eq!(ta.app.project.sentences.len(), sentences_len_before);
}
