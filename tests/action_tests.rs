mod common;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use sm_tui::action::{key_to_action, Action, Focus, Modal};

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl_press(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

fn shift_press(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::SHIFT)
}

#[test]
fn test_global_esc() {
    assert_eq!(
        key_to_action(press(KeyCode::Esc), Focus::Sentences, None, false, false),
        Some(Action::Back)
    );
}

#[test]
fn test_global_f1() {
    assert_eq!(
        key_to_action(press(KeyCode::F(1)), Focus::Sentences, None, false, false),
        Some(Action::OpenHelp)
    );
}

#[test]
fn test_global_f2() {
    assert_eq!(
        key_to_action(press(KeyCode::F(2)), Focus::Sentences, None, false, false),
        Some(Action::OpenSources)
    );
}

#[test]
fn test_global_f3() {
    assert_eq!(
        key_to_action(press(KeyCode::F(3)), Focus::Sentences, None, false, false),
        Some(Action::OpenSpeakers)
    );
}

#[test]
fn test_global_f4() {
    assert_eq!(
        key_to_action(press(KeyCode::F(4)), Focus::Sentences, None, false, false),
        Some(Action::OpenParams)
    );
}

#[test]
fn test_global_f5() {
    assert_eq!(
        key_to_action(press(KeyCode::F(5)), Focus::Sentences, None, false, false),
        Some(Action::OpenExport)
    );
}

#[test]
fn test_global_ctrl_q() {
    assert_eq!(
        key_to_action(ctrl_press('q'), Focus::Sentences, None, false, false),
        Some(Action::Quit)
    );
}

#[test]
fn test_global_ctrl_s() {
    assert_eq!(
        key_to_action(ctrl_press('s'), Focus::Sentences, None, false, false),
        Some(Action::Save)
    );
}

#[test]
fn test_global_ctrl_o() {
    assert_eq!(
        key_to_action(ctrl_press('o'), Focus::Sentences, None, false, false),
        Some(Action::OpenProject)
    );
}

#[test]
fn test_global_ctrl_n() {
    assert_eq!(
        key_to_action(ctrl_press('n'), Focus::Sentences, None, false, false),
        Some(Action::NewProject)
    );
}

#[test]
fn test_input_enter() {
    assert_eq!(
        key_to_action(press(KeyCode::Enter), Focus::Sentences, None, true, false),
        Some(Action::Confirm)
    );
}

#[test]
fn test_input_other_returns_noop() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('x')),
            Focus::Sentences,
            None,
            true,
            false
        ),
        Some(Action::Noop)
    );
}

#[test]
fn test_mpv_space() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char(' ')),
            Focus::Sentences,
            None,
            false,
            true
        ),
        Some(Action::PlayPause)
    );
}

#[test]
fn test_mpv_left() {
    assert_eq!(
        key_to_action(press(KeyCode::Left), Focus::Sentences, None, false, true),
        Some(Action::SeekBack)
    );
}

#[test]
fn test_mpv_shift_left() {
    let key = KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT);
    assert_eq!(
        key_to_action(key, Focus::Sentences, None, false, true),
        Some(Action::SeekBackSmall)
    );
}

#[test]
fn test_mpv_right() {
    assert_eq!(
        key_to_action(press(KeyCode::Right), Focus::Sentences, None, false, true),
        Some(Action::SeekForward)
    );
}

#[test]
fn test_mpv_shift_right() {
    let key = KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT);
    assert_eq!(
        key_to_action(key, Focus::Sentences, None, false, true),
        Some(Action::SeekForwardSmall)
    );
}

#[test]
fn test_mpv_up() {
    assert_eq!(
        key_to_action(press(KeyCode::Up), Focus::Sentences, None, false, true),
        Some(Action::VolumeUp)
    );
}

#[test]
fn test_mpv_down() {
    assert_eq!(
        key_to_action(press(KeyCode::Down), Focus::Sentences, None, false, true),
        Some(Action::VolumeDown)
    );
}

#[test]
fn test_sentences_j() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('j')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::Down)
    );
}

#[test]
fn test_sentences_k() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('k')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::Up)
    );
}

#[test]
fn test_sentences_g() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('g')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::Top)
    );
}

#[test]
fn test_sentences_shift_g() {
    assert_eq!(
        key_to_action(shift_press('G'), Focus::Sentences, None, false, false),
        Some(Action::Bottom)
    );
}

#[test]
fn test_sentences_a() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('a')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::AddSentence)
    );
}

#[test]
fn test_sentences_e() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('e')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::EditSentence)
    );
}

#[test]
fn test_sentences_d() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('d')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::DeleteSentence)
    );
}

#[test]
fn test_sentences_r() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('r')),
            Focus::Sentences,
            None,
            false,
            false
        ),
        Some(Action::RunPipeline)
    );
}

#[test]
fn test_sentences_shift_r() {
    let key = KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE);
    assert_eq!(
        key_to_action(key, Focus::Sentences, None, false, false),
        Some(Action::RunAllPipeline)
    );
}

#[test]
fn test_sentences_ctrl_j() {
    let key = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
    assert_eq!(
        key_to_action(key, Focus::Sentences, None, false, false),
        Some(Action::MoveSentenceDown)
    );
}

#[test]
fn test_sentences_ctrl_k() {
    let key = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert_eq!(
        key_to_action(key, Focus::Sentences, None, false, false),
        Some(Action::MoveSentenceUp)
    );
}

#[test]
fn test_attempt_n() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('n')),
            Focus::Attempt,
            None,
            false,
            false
        ),
        Some(Action::NewAttempt)
    );
}

#[test]
fn test_attempt_x() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('x')),
            Focus::Attempt,
            None,
            false,
            false
        ),
        Some(Action::DeleteAttempt)
    );
}

#[test]
fn test_attempt_s() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('s')),
            Focus::Attempt,
            None,
            false,
            false
        ),
        Some(Action::SelectAttempt)
    );
}

#[test]
fn test_attempt_left() {
    assert_eq!(
        key_to_action(press(KeyCode::Left), Focus::Attempt, None, false, false),
        Some(Action::PrevAttempt)
    );
}

#[test]
fn test_attempt_right() {
    assert_eq!(
        key_to_action(press(KeyCode::Right), Focus::Attempt, None, false, false),
        Some(Action::NextAttempt)
    );
}

#[test]
fn test_attempt_1() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('1')),
            Focus::Attempt,
            None,
            false,
            false
        ),
        Some(Action::PreviewSpan(1))
    );
}

#[test]
fn test_attempt_9() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('9')),
            Focus::Attempt,
            None,
            false,
            false
        ),
        Some(Action::PreviewSpan(9))
    );
}

#[test]
fn test_attempt_shift_p() {
    let key = KeyEvent::new(KeyCode::Char('P'), KeyModifiers::NONE);
    assert_eq!(
        key_to_action(key, Focus::Attempt, None, false, false),
        Some(Action::PreviewSpan(0))
    );
}

#[test]
fn test_sources_modal_a() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('a')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::AddSource)
    );
}

#[test]
fn test_sources_modal_i() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('i')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::IndexSource)
    );
}

#[test]
fn test_sources_modal_d() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('d')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::DeleteSource)
    );
}

#[test]
fn test_sources_modal_u() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('u')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::AddSourceUrl)
    );
}

#[test]
fn test_speakers_modal_a() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('a')),
            Focus::Sentences,
            Some(&Modal::Speakers),
            false,
            false
        ),
        Some(Action::AddSpeaker)
    );
}

#[test]
fn test_speakers_modal_d() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('d')),
            Focus::Sentences,
            Some(&Modal::Speakers),
            false,
            false
        ),
        Some(Action::DeleteSpeaker)
    );
}

#[test]
fn test_params_modal_left() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Left),
            Focus::Sentences,
            Some(&Modal::Params),
            false,
            false
        ),
        Some(Action::Decrease)
    );
}

#[test]
fn test_params_modal_right() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Right),
            Focus::Sentences,
            Some(&Modal::Params),
            false,
            false
        ),
        Some(Action::Increase)
    );
}

#[test]
fn test_params_modal_r() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('r')),
            Focus::Sentences,
            Some(&Modal::Params),
            false,
            false
        ),
        Some(Action::ResetParams)
    );
}

#[test]
fn test_params_modal_enter() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Enter),
            Focus::Sentences,
            Some(&Modal::Params),
            false,
            false
        ),
        Some(Action::Confirm)
    );
}

#[test]
fn test_export_modal_space() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char(' ')),
            Focus::Sentences,
            Some(&Modal::Export),
            false,
            false
        ),
        Some(Action::ToggleExport)
    );
}

#[test]
fn test_export_modal_enter() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Enter),
            Focus::Sentences,
            Some(&Modal::Export),
            false,
            false
        ),
        Some(Action::Confirm)
    );
}

#[test]
fn test_modal_navigation_shared_j() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('j')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::Down)
    );
}

#[test]
fn test_modal_navigation_shared_k() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('k')),
            Focus::Sentences,
            Some(&Modal::Sources),
            false,
            false
        ),
        Some(Action::Up)
    );
}

#[test]
fn test_input_blocks_actions() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('j')),
            Focus::Sentences,
            None,
            true,
            false
        ),
        Some(Action::Noop)
    );
}

#[test]
fn test_mpv_blocks_actions() {
    assert_eq!(
        key_to_action(
            press(KeyCode::Char('j')),
            Focus::Sentences,
            None,
            false,
            true
        ),
        Some(Action::Noop)
    );
}
