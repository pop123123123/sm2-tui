mod common;
use common::TestApp;

use sm_tui::action::Action;

#[test]
fn test_navigate_up_down() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    ta.add_sentence_via_input("two");
    ta.add_sentence_via_input("three");
    assert_eq!(ta.app.selected_sentence_idx(), Some(2));
    ta.app.dispatch(Action::Up);
    assert_eq!(ta.app.selected_sentence_idx(), Some(1));
    ta.app.dispatch(Action::Down);
    assert_eq!(ta.app.selected_sentence_idx(), Some(2));
}

#[test]
fn test_navigate_up_from_first_stays() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
    ta.app.dispatch(Action::Up);
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
}

#[test]
fn test_navigate_down_from_last_stays() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
    ta.app.dispatch(Action::Down);
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
}

#[test]
fn test_navigate_top() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    ta.add_sentence_via_input("two");
    ta.add_sentence_via_input("three");
    ta.app.dispatch(Action::Up);
    ta.app.dispatch(Action::Top);
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
}

#[test]
fn test_navigate_bottom() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    ta.add_sentence_via_input("two");
    ta.add_sentence_via_input("three");
    ta.app.dispatch(Action::Top);
    ta.app.dispatch(Action::Bottom);
    assert_eq!(ta.app.selected_sentence_idx(), Some(2));
}

#[test]
fn test_navigate_empty_sentences() {
    let mut ta = TestApp::new();
    ta.app.dispatch(Action::Down);
    ta.app.dispatch(Action::Up);
    assert!(ta.app.selected_sentence_idx().is_none());
}

#[test]
fn test_tab_switches_to_attempt() {
    let mut ta = TestApp::new();
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Sentences);
    ta.app.dispatch(Action::Tab);
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Attempt);
}

#[test]
fn test_delete_sentence_confirm() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    assert_eq!(ta.app.project.sentences.len(), 1);
    ta.app.dispatch(Action::DeleteSentence);
    assert!(ta.app.confirm_state.is_some());
    ta.app.dispatch(Action::Confirm);
    assert_eq!(ta.app.project.sentences.len(), 0);
    assert!(ta.app.dirty);
}

#[test]
fn test_move_sentence_up() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    ta.add_sentence_via_input("two");
    assert_eq!(ta.app.project.sentences[1].text, "two");
    ta.app.dispatch(Action::MoveSentenceUp);
    assert_eq!(ta.app.project.sentences[0].text, "two");
    assert_eq!(ta.app.project.sentences[1].text, "one");
}

#[test]
fn test_move_sentence_up_at_top_no_change() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    let id_before = ta.app.project.sentences[0].id.clone();
    ta.app.dispatch(Action::MoveSentenceUp);
    assert_eq!(ta.app.project.sentences[0].id, id_before);
}

#[test]
fn test_move_sentence_down() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    ta.add_sentence_via_input("two");
    ta.app.dispatch(Action::Top);
    assert_eq!(ta.app.selected_sentence_idx(), Some(0));
    ta.app.dispatch(Action::MoveSentenceDown);
    assert_eq!(ta.app.project.sentences[0].text, "two");
}

#[test]
fn test_move_sentence_down_at_bottom_no_change() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("one");
    let id_before = ta.app.project.sentences[0].id.clone();
    ta.app.dispatch(Action::MoveSentenceDown);
    assert_eq!(ta.app.project.sentences[0].id, id_before);
}

#[test]
fn test_select_sentence_switches_focus() {
    let mut ta = TestApp::new();
    ta.add_sentence_via_input("hello");
    ta.app.focus = sm_tui::action::Focus::Sentences;
    ta.app.dispatch(Action::SelectSentence);
    assert_eq!(ta.app.focus, sm_tui::action::Focus::Attempt);
}
