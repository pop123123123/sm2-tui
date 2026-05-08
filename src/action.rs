use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sentences,
    Attempt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    Sources,
    Speakers,
    Params,
    Export,
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Top,
    Bottom,
    Tab,
    ShiftTab,

    AddSentence,
    EditSentence,
    DeleteSentence,
    MoveSentenceUp,
    MoveSentenceDown,
    SelectSentence,
    ChangeSpeaker,
    ChangeTargetSpeaker,

    RunPipeline,
    RunAllPipeline,
    RerunSynth,
    Rematch,
    Rerender,

    NewAttempt,
    NextAttempt,
    PrevAttempt,
    SelectAttempt,
    DeleteAttempt,
    UseCandidate(usize),

    PreviewOutput,
    PreviewSpan(usize),
    PlayPause,
    Stop,
    SeekForward,
    SeekBack,
    SeekForwardSmall,
    SeekBackSmall,
    VolumeUp,
    VolumeDown,

    OpenSources,
    OpenSpeakers,
    OpenParams,
    OpenExport,
    OpenHelp,

    AddSource,
    AddSourceUrl,
    DeleteSource,
    RenameSource,
    AssignSpeaker,
    IndexSource,
    DiarizeSource,
    IngestSource,
    Reconcile,

    AddSpeaker,
    CloneSpeaker,
    DeleteSpeaker,
    PreviewSpeaker,
    RenameSpeaker,

    Decrease,
    Increase,
    ResetParams,

    ToggleExport,
    ToggleAllOn,
    ToggleAllOff,
    ToggleVideo,

    Save,
    SaveAs,
    OpenProject,
    NewProject,

    Confirm,
    Cancel,
    Quit,
    Back,

    Noop,
}

pub fn key_to_action(
    key: KeyEvent,
    focus: Focus,
    modal: Option<&Modal>,
    input_active: bool,
    mpv_active: bool,
) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    if let Some(action) = global_key(&key) {
        return Some(action);
    }

    if input_active {
        return input_key(&key);
    }

    if mpv_active {
        return mpv_key(&key);
    }

    if let Some(m) = modal {
        return modal_key(&key, m);
    }

    match focus {
        Focus::Sentences => sentences_key(&key),
        Focus::Attempt => attempt_key(&key),
    }
}

fn ctrl(key: &KeyEvent, c: char) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char(x) if x == c)
}

fn shift_char(key: &KeyEvent, upper: char, lower: char) -> bool {
    matches!(&key.code, KeyCode::Char(c) if *c == upper)
        || (key.modifiers.contains(KeyModifiers::SHIFT)
            && matches!(&key.code, KeyCode::Char(c) if *c == lower))
}

fn ctrl_shift(key: &KeyEvent, c: char) -> bool {
    key.modifiers
        .contains(KeyModifiers::CONTROL | KeyModifiers::SHIFT)
        && matches!(key.code, KeyCode::Char(x) if x == c)
}

fn global_key(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Esc => Some(Action::Back),
        KeyCode::F(1) => Some(Action::OpenHelp),
        KeyCode::F(2) => Some(Action::OpenSources),
        KeyCode::F(3) => Some(Action::OpenSpeakers),
        KeyCode::F(4) => Some(Action::OpenParams),
        KeyCode::F(5) => Some(Action::OpenExport),
        _ => {
            if ctrl_shift(key, 'S') {
                Some(Action::SaveAs)
            } else if ctrl(key, 'q') || ctrl(key, 'c') {
                Some(Action::Quit)
            } else if ctrl(key, 's') {
                Some(Action::Save)
            } else if ctrl(key, 'o') {
                Some(Action::OpenProject)
            } else if ctrl(key, 'n') {
                Some(Action::NewProject)
            } else {
                None
            }
        }
    }
}

fn input_key(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Enter => Some(Action::Confirm),
        _ => Some(Action::Noop),
    }
}

fn mpv_key(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Char(' ') => Some(Action::PlayPause),
        KeyCode::Char('s') => Some(Action::Stop),
        KeyCode::Left => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(Action::SeekBackSmall)
            } else {
                Some(Action::SeekBack)
            }
        }
        KeyCode::Right => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(Action::SeekForwardSmall)
            } else {
                Some(Action::SeekForward)
            }
        }
        KeyCode::Up => Some(Action::VolumeUp),
        KeyCode::Down => Some(Action::VolumeDown),
        _ => Some(Action::Noop),
    }
}

fn modal_key(key: &KeyEvent, modal: &Modal) -> Option<Action> {
    match modal {
        Modal::Help => Some(Action::Back),
        Modal::Sources => sources_modal_key(key),
        Modal::Speakers => speakers_modal_key(key),
        Modal::Params => params_modal_key(key),
        Modal::Export => export_modal_key(key),
    }
}

fn sources_modal_key(key: &KeyEvent) -> Option<Action> {
    if let Some(action) = navigation_and_modal_shared(key) {
        return Some(action);
    }
    if ctrl(key, 'z') {
        return Some(Action::Reconcile);
    }
    match &key.code {
        KeyCode::Char('a') => Some(Action::AddSource),
        KeyCode::Char('c') => Some(Action::AssignSpeaker),
        KeyCode::Char('d') => Some(Action::DeleteSource),
        KeyCode::Char('f') => Some(Action::IngestSource),
        KeyCode::Char('i') => Some(Action::IndexSource),
        KeyCode::Char('r') => Some(Action::RenameSource),
        KeyCode::Char('z') => Some(Action::DiarizeSource),
        KeyCode::Char('u') => Some(Action::AddSourceUrl),
        _ => None,
    }
}

fn speakers_modal_key(key: &KeyEvent) -> Option<Action> {
    if let Some(action) = navigation_and_modal_shared(key) {
        return Some(action);
    }
    match &key.code {
        KeyCode::Char('a') => Some(Action::AddSpeaker),
        KeyCode::Char('c') => Some(Action::CloneSpeaker),
        KeyCode::Char('d') => Some(Action::DeleteSpeaker),
        KeyCode::Char('p') => Some(Action::PreviewSpeaker),
        KeyCode::Char('r') => Some(Action::RenameSpeaker),
        _ => None,
    }
}

fn params_modal_key(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Char('j') | KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::Up),
        KeyCode::Left => Some(Action::Decrease),
        KeyCode::Right => Some(Action::Increase),
        KeyCode::Char('r') => Some(Action::ResetParams),
        KeyCode::Enter => Some(Action::Confirm),
        _ => None,
    }
}

fn export_modal_key(key: &KeyEvent) -> Option<Action> {
    if let Some(action) = navigation_and_modal_shared(key) {
        return Some(action);
    }
    match &key.code {
        KeyCode::Char(' ') => Some(Action::ToggleExport),
        KeyCode::Char('a') => Some(Action::ToggleAllOn),
        KeyCode::Char('n') => Some(Action::ToggleAllOff),
        KeyCode::Char('v') => Some(Action::ToggleVideo),
        KeyCode::Enter => Some(Action::Confirm),
        _ => None,
    }
}

fn no_ctrl_alt(key: &KeyEvent) -> bool {
    !key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

fn navigation_and_modal_shared(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Char('j') if no_ctrl_alt(key) => Some(Action::Down),
        KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') if no_ctrl_alt(key) => Some(Action::Up),
        KeyCode::Up => Some(Action::Up),
        KeyCode::Char('g') if no_ctrl_alt(key) => Some(Action::Top),
        KeyCode::Char('G') if no_ctrl_alt(key) => Some(Action::Bottom),
        _ => None,
    }
}

fn sentences_key(key: &KeyEvent) -> Option<Action> {
    if let Some(action) = navigation_and_sentences_shared(key) {
        return Some(action);
    }
    match &key.code {
        KeyCode::Char('a') => Some(Action::AddSentence),
        KeyCode::Char('e') => Some(Action::EditSentence),
        KeyCode::Char('d') => Some(Action::DeleteSentence),
        KeyCode::Char('c') => Some(Action::ChangeSpeaker),
        KeyCode::Char('r') => Some(Action::RunPipeline),
        KeyCode::Char('p') => Some(Action::PreviewOutput),
        KeyCode::Enter => Some(Action::SelectSentence),
        _ => {
            if ctrl(key, 'j') || ctrl_down(key) {
                Some(Action::MoveSentenceDown)
            } else if ctrl(key, 'k') || ctrl_up(key) {
                Some(Action::MoveSentenceUp)
            } else if shift_char(key, 'R', 'r') {
                Some(Action::RunAllPipeline)
            } else if ctrl(key, 't') {
                Some(Action::ChangeTargetSpeaker)
            } else {
                None
            }
        }
    }
}

fn navigation_and_sentences_shared(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Char('j') if no_ctrl_alt(key) => Some(Action::Down),
        KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') if no_ctrl_alt(key) => Some(Action::Up),
        KeyCode::Up => Some(Action::Up),
        KeyCode::Char('g') if no_ctrl_alt(key) => Some(Action::Top),
        KeyCode::Char('G') if no_ctrl_alt(key) => Some(Action::Bottom),
        KeyCode::Tab => Some(Action::Tab),
        KeyCode::BackTab => Some(Action::ShiftTab),
        _ => None,
    }
}

fn attempt_key(key: &KeyEvent) -> Option<Action> {
    if let Some(action) = navigation_shared(key) {
        return Some(action);
    }
    match &key.code {
        KeyCode::Char('n') => Some(Action::NewAttempt),
        KeyCode::Char('s') => Some(Action::SelectAttempt),
        KeyCode::Char('x') => Some(Action::DeleteAttempt),
        KeyCode::Char('e') => Some(Action::EditSentence),
        KeyCode::Char('p') => Some(Action::PreviewOutput),
        KeyCode::Left => Some(Action::PrevAttempt),
        KeyCode::Right => Some(Action::NextAttempt),
        KeyCode::Char('1') => Some(Action::PreviewSpan(1)),
        KeyCode::Char('2') => Some(Action::PreviewSpan(2)),
        KeyCode::Char('3') => Some(Action::PreviewSpan(3)),
        KeyCode::Char('4') => Some(Action::PreviewSpan(4)),
        KeyCode::Char('5') => Some(Action::PreviewSpan(5)),
        KeyCode::Char('6') => Some(Action::PreviewSpan(6)),
        KeyCode::Char('7') => Some(Action::PreviewSpan(7)),
        KeyCode::Char('8') => Some(Action::PreviewSpan(8)),
        KeyCode::Char('9') => Some(Action::PreviewSpan(9)),
        _ => {
            if shift_char(key, 'P', 'p') {
                Some(Action::PreviewSpan(0))
            } else if ctrl(key, 'r') {
                Some(Action::RerunSynth)
            } else if ctrl(key, 'm') {
                Some(Action::Rematch)
            } else if ctrl(key, 'e') {
                Some(Action::Rerender)
            } else if ctrl(key, 't') {
                Some(Action::ChangeTargetSpeaker)
            } else {
                None
            }
        }
    }
}

fn navigation_shared(key: &KeyEvent) -> Option<Action> {
    match &key.code {
        KeyCode::Char('j') if no_ctrl_alt(key) => Some(Action::Down),
        KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') if no_ctrl_alt(key) => Some(Action::Up),
        KeyCode::Up => Some(Action::Up),
        _ => None,
    }
}

fn ctrl_down(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Down
}

fn ctrl_up(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Up
}
