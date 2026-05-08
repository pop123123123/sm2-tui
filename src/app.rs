use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::widgets::ListState;
use serde_json;

use crate::action::{Action, Focus, Modal};
use crate::backend::{Backend, BackendCmd, BackendEvent};
use crate::config::Config;
use crate::player::MpvHandle;
use crate::project::{
    Attempt, AttemptStatus, CandidateInfo, GlobalParams, Metrics, Project, ProjectSource,
    ProjectSpeaker, Sentence, SentenceStatus, StepStatus,
};

const DEFAULT_PROJECT_FILENAME: &str = "project.json";

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

pub struct App {
    pub config: Config,
    pub backend_path: PathBuf,
    pub data_dir: PathBuf,

    pub project: Project,
    pub project_path: Option<PathBuf>,
    pub dirty: bool,

    pub focus: Focus,
    pub modal: Option<Modal>,
    pub input_state: InputState,
    pub confirm_state: Option<ConfirmDialog>,

    pub sentence_list_state: ListState,
    pub source_list_state: ListState,
    pub speaker_list_state: ListState,
    pub candidate_list_state: ListState,
    pub param_index: usize,
    pub span_list_state: ListState,

    pub backend: Backend,
    pub(crate) backend_cmd_tx: tokio::sync::mpsc::UnboundedSender<BackendCmd>,
    pub active_tasks: HashMap<u64, ActiveTask>,
    pub next_task_id: u64,
    pub progress: Option<ProgressInfo>,

    pub mpv: Option<MpvHandle>,
    pub previewing_span: Option<usize>,
    pub playing_label: Option<String>,
    pub export_video: bool,

    pub flash: Option<FlashMessage>,
    pub should_quit: bool,
}

// ---------------------------------------------------------------------------
// Supporting types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct InputState {
    pub active: bool,
    pub prompt: String,
    pub buffer: String,
    pub cursor: usize,
    pub action: InputAction,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            active: false,
            prompt: String::new(),
            buffer: String::new(),
            cursor: 0,
            action: InputAction::AddSentence,
        }
    }
}

#[derive(Debug, Clone)]
pub enum InputAction {
    AddSentence,
    EditSentence { sentence_id: String },
    RenameSource { source_id: i64 },
    RenameSpeaker { speaker_id: i64 },
    AddSource { speaker_label: String },
    AddSpeaker,
    ProjectName,
    SaveAsPath,
    BackendPath,
    UrlIngest { speaker_label: String },
    FileIngest { speaker_label: String },
}

#[derive(Debug, Clone)]
pub struct ConfirmDialog {
    pub message: String,
    pub action: ConfirmAction,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteSentence {
        sentence_id: String,
    },
    DeleteSource {
        source_id: i64,
    },
    DeleteSpeaker {
        speaker_id: i64,
    },
    DeleteAttempt {
        sentence_id: String,
        attempt_id: String,
    },
    NewProject,
    Quit,
}

#[derive(Debug, Clone)]
pub struct ActiveTask {
    pub sentence_id: Option<String>,
    pub attempt_id: Option<String>,
    pub step: String,
}

#[derive(Debug, Clone)]
pub struct ProgressInfo {
    pub step: String,
    pub percent: u16,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct FlashMessage {
    pub text: String,
    pub level: FlashLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashLevel {
    Info,
    Error,
    Success,
}

// Internal: captures the data needed to kick off the next pipeline step.
enum NextStep {
    Match {
        sid: String,
        tts_wav: String,
        plan_path: String,
        attempt_id: String,
        lambda_dur: f64,
        lambda_cut: f64,
        lambda_contiguity: f64,
        text: String,
        speaker_label: String,
        target_speaker_label: Option<String>,
    },
    Render {
        sid: String,
        attempt_id: String,
        plan_path: String,
        output_wav: String,
    },
}

// ---------------------------------------------------------------------------
// App implementation
// ---------------------------------------------------------------------------

impl App {
    // -----------------------------------------------------------------------
    // Construction
    // -----------------------------------------------------------------------

    pub fn new(config: Config, backend_path: PathBuf, data_dir: PathBuf) -> Result<Self> {
        let (backend, cmd_tx) = Backend::new(backend_path.clone(), data_dir.clone());
        let project = Project::new(String::new());

        Ok(Self {
            config,
            backend_path,
            data_dir,
            project,
            project_path: None,
            dirty: false,
            focus: Focus::Sentences,
            modal: None,
            input_state: InputState::default(),
            confirm_state: None,
            sentence_list_state: ListState::default(),
            source_list_state: ListState::default(),
            speaker_list_state: ListState::default(),
            candidate_list_state: ListState::default(),
            param_index: 0,
            span_list_state: ListState::default(),
            backend,
            backend_cmd_tx: cmd_tx,
            active_tasks: HashMap::new(),
            next_task_id: 0,
            progress: None,
            mpv: None,
            previewing_span: None,
            playing_label: None,
            export_video: false,
            flash: None,
            should_quit: false,
        })
    }

    #[allow(dead_code)]
    pub fn new_test(
        config: Config,
        backend: Backend,
        cmd_tx: tokio::sync::mpsc::UnboundedSender<BackendCmd>,
    ) -> Self {
        let project = Project::new("test".to_string());
        let backend_path = config.backend_path.clone();
        let data_dir = config.projects_dir.clone();

        Self {
            config,
            backend_path,
            data_dir,
            project,
            project_path: None,
            dirty: false,
            focus: Focus::Sentences,
            modal: None,
            input_state: InputState::default(),
            confirm_state: None,
            sentence_list_state: ListState::default(),
            source_list_state: ListState::default(),
            speaker_list_state: ListState::default(),
            candidate_list_state: ListState::default(),
            param_index: 0,
            span_list_state: ListState::default(),
            backend,
            backend_cmd_tx: cmd_tx,
            active_tasks: HashMap::new(),
            next_task_id: 0,
            progress: None,
            mpv: None,
            previewing_span: None,
            playing_label: None,
            export_video: false,
            flash: None,
            should_quit: false,
        }
    }

    // -----------------------------------------------------------------------
    // Task id allocation
    // -----------------------------------------------------------------------

    pub fn alloc_task_id(&mut self) -> u64 {
        let id = self.next_task_id;
        self.next_task_id += 1;
        id
    }

    // -----------------------------------------------------------------------
    // State helpers
    // -----------------------------------------------------------------------

    pub fn selected_sentence_idx(&self) -> Option<usize> {
        self.sentence_list_state.selected()
    }

    pub fn selected_sentence(&self) -> Option<&Sentence> {
        let idx = self.sentence_list_state.selected()?;
        self.project.sentences.get(idx)
    }

    pub fn selected_sentence_id(&self) -> Option<String> {
        self.selected_sentence().map(|s| s.id.clone())
    }

    pub fn selected_attempt_idx(&self) -> Option<usize> {
        let sentence = self.selected_sentence()?;
        sentence.selected_attempt_idx
    }

    pub fn selected_attempt(&self) -> Option<&Attempt> {
        self.selected_sentence()?.selected_attempt()
    }

    fn selected_sentence_mut(&mut self) -> Option<&mut Sentence> {
        let idx = self.sentence_list_state.selected()?;
        self.project.sentences.get_mut(idx)
    }

    // -----------------------------------------------------------------------
    // Sync list states
    // -----------------------------------------------------------------------

    fn sync_list_states(&mut self) {
        let n_sentences = self.project.sentences.len();
        if n_sentences == 0 {
            self.sentence_list_state.select(None);
        } else {
            let sel = self.sentence_list_state.selected().unwrap_or(0);
            self.sentence_list_state
                .select(Some(sel.min(n_sentences - 1)));
        }

        let n_sources = self.project.sources.len();
        if n_sources == 0 {
            self.source_list_state.select(None);
        } else {
            let sel = self.source_list_state.selected().unwrap_or(0);
            self.source_list_state.select(Some(sel.min(n_sources - 1)));
        }

        let n_speakers = self.project.speakers.len();
        if n_speakers == 0 {
            self.speaker_list_state.select(None);
        } else {
            let sel = self.speaker_list_state.selected().unwrap_or(0);
            self.speaker_list_state
                .select(Some(sel.min(n_speakers - 1)));
        }

        let n_candidates = self
            .selected_attempt()
            .map(|a| a.candidates.len())
            .unwrap_or(0);
        if n_candidates == 0 {
            self.candidate_list_state.select(None);
        } else {
            let sel = self.candidate_list_state.selected().unwrap_or(0);
            self.candidate_list_state
                .select(Some(sel.min(n_candidates - 1)));
        }

        if self.param_index >= 5 {
            self.param_index = 0;
        }
    }

    pub fn sync_speakers_from_db(&mut self) {
        let db_path = self.data_dir.join("index.db");
        if !db_path.exists() {
            return;
        }
        if let Ok(db) = crate::db::Db::open(&db_path) {
            if let Ok(db_speakers) = db.list_speakers() {
                for row in db_speakers {
                    if !self
                        .project
                        .speakers
                        .iter()
                        .any(|s| s.speaker_id == row.id)
                    {
                        self.project.speakers.push(ProjectSpeaker {
                            speaker_id: row.id,
                            label: row.label,
                            ref_wav_path: row.ref_wav_path,
                        });
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Sentence status
    // -----------------------------------------------------------------------

    pub fn sentence_status_icon(&self, sentence: &Sentence) -> &str {
        match sentence.status_summary() {
            SentenceStatus::NotStarted => "○",
            SentenceStatus::InProgress => "◉",
            SentenceStatus::Done => "●",
            SentenceStatus::Error => "✕",
        }
    }

    // -----------------------------------------------------------------------
    // Flash message
    // -----------------------------------------------------------------------

    pub fn flash(&mut self, text: &str, level: FlashLevel) {
        self.flash = Some(FlashMessage {
            text: text.to_string(),
            level,
        });
    }

    // -----------------------------------------------------------------------
    // Verify cache files
    // -----------------------------------------------------------------------

    pub fn verify_cache_files(attempt: &Attempt, data_dir: &Path) -> AttemptStatus {
        let _ = data_dir;
        let mut status = AttemptStatus::default();
        if !attempt.tts_wav.is_empty() && Path::new(&attempt.tts_wav).exists() {
            status.synth = StepStatus::Done;
        }
        if !attempt.plan_path.is_empty() && Path::new(&attempt.plan_path).exists() {
            status.match_ = StepStatus::Done;
        }
        if !attempt.output_wav.is_empty() && Path::new(&attempt.output_wav).exists() {
            status.render = StepStatus::Done;
        }
        status
    }

    // -----------------------------------------------------------------------
    // Save / load
    // -----------------------------------------------------------------------

    fn save_project(&mut self) -> Result<()> {
        let path = match &self.project_path {
            Some(p) => p.clone(),
            None => self.data_dir.join(DEFAULT_PROJECT_FILENAME),
        };
        self.project.save(&path)?;
        self.project_path = Some(path.clone());
        self.dirty = false;
        self.flash(
            &format!("Saved: {}", path.display()),
            FlashLevel::Success,
        );
        Ok(())
    }

    pub fn load_project(&mut self, path: &Path) -> Result<()> {
        let project = Project::load(path)?;
        self.project = project;
        self.project_path = Some(path.to_path_buf());
        self.dirty = false;
        self.sync_list_states();
        self.sync_speakers_from_db();
        self.flash("Project loaded", FlashLevel::Success);

        let data_dir = self.data_dir.clone();
        for sentence in &mut self.project.sentences {
            for attempt in &mut sentence.attempts {
                let actual = Self::verify_cache_files(attempt, &data_dir);
                attempt.status = actual;
            }
        }

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Input handling
    // -----------------------------------------------------------------------

    fn process_input_confirm(&mut self) {
        let state = self.input_state.clone();
        let buffer = state.buffer.trim().to_string();

        match &state.action {
            InputAction::AddSentence => {
                if !buffer.is_empty() {
                    let speaker = self
                        .project
                        .speakers
                        .first()
                        .map(|s| s.label.clone())
                        .unwrap_or_default();
                    let sentence = Sentence::new(buffer, speaker);
                    self.project.sentences.push(sentence);
                    self.dirty = true;
                    self.sync_list_states();
                    let last = self.project.sentences.len().saturating_sub(1);
                    self.sentence_list_state.select(Some(last));
                }
            }
            InputAction::EditSentence { sentence_id } => {
                if !buffer.is_empty() {
                    if let Some(sentence) = self.project.sentence_mut(sentence_id) {
                        sentence.text = buffer;
                        self.cancel_sentence_pipeline(sentence_id);
                        self.dirty = true;
                    }
                }
            }
            InputAction::RenameSource { source_id } => {
                if !buffer.is_empty() {
                    if let Some(source) = self
                        .project
                        .sources
                        .iter_mut()
                        .find(|s| s.source_id == *source_id)
                    {
                        source.label = buffer;
                        self.dirty = true;
                    }
                }
            }
            InputAction::RenameSpeaker { speaker_id } => {
                if !buffer.is_empty() {
                    if let Some(speaker) = self
                        .project
                        .speakers
                        .iter_mut()
                        .find(|s| s.speaker_id == *speaker_id)
                    {
                        speaker.label = buffer;
                        self.dirty = true;
                    }
                }
            }
            InputAction::AddSource { speaker_label } => {
                if !buffer.is_empty() {
                    let source_id = self.project.next_source_id();
                    let source = ProjectSource {
                        source_id,
                        label: format!("source-{}", source_id),
                        speaker_id: self
                            .project
                            .speakers
                            .iter()
                            .find(|s| s.label == *speaker_label)
                            .map(|s| s.speaker_id)
                            .unwrap_or(0),
                        path: buffer.clone(),
                        original_path: String::new(),
                        video_path: None,
                        duration_ms: 0,
                        indexed: false,
                        diarized: false,
                    };
                    self.project.sources.push(source);
                    self.dirty = true;
                }
            }
            InputAction::AddSpeaker => {
                if !buffer.is_empty() {
                    let speaker_id = self.project.next_speaker_id();
                    let speaker = ProjectSpeaker {
                        speaker_id,
                        label: buffer,
                        ref_wav_path: None,
                    };
                    self.project.speakers.push(speaker);
                    self.dirty = true;
                }
            }
            InputAction::ProjectName => {
                if !buffer.is_empty() {
                    let path = Path::new(&buffer);
                    if path.exists() && path.extension().map_or(false, |e| e == "json") {
                        if let Err(e) = self.load_project(path) {
                            self.flash(&format!("Failed to load: {}", e), FlashLevel::Error);
                        }
                    } else {
                        self.project.name = buffer;
                        self.dirty = true;
                    }
                }
            }
            InputAction::SaveAsPath => {
                if !buffer.is_empty() {
                    let path = PathBuf::from(&buffer);
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Err(e) = self.project.save(&path) {
                        self.flash(&format!("Save failed: {}", e), FlashLevel::Error);
                    } else {
                        self.project_path = Some(path);
                        self.dirty = false;
                        self.flash(
                            &format!("Saved: {}", buffer),
                            FlashLevel::Success,
                        );
                    }
                }
            }
            InputAction::BackendPath => {
                if !buffer.is_empty() {
                    self.backend_path = PathBuf::from(&buffer);
                    self.flash(
                        &format!("Backend path set to: {}", buffer),
                        FlashLevel::Info,
                    );
                }
            }
            InputAction::UrlIngest { speaker_label } => {
                if !buffer.is_empty() {
                    let speaker_label = speaker_label.clone();
                    let url = buffer.clone();
                    let task_id = self.alloc_task_id();
                    self.active_tasks.insert(
                        task_id,
                        ActiveTask {
                            sentence_id: None,
                            attempt_id: None,
                            step: "ingest".to_string(),
                        },
                    );
                    let _ = self.backend_cmd_tx.send(BackendCmd::RunYtIngest {
                        task_id,
                        url,
                        speaker_label,
                        source_id: None,
                    });
                    self.flash("Downloading…", FlashLevel::Info);
                }
            }
            InputAction::FileIngest { speaker_label } => {
                if !buffer.is_empty() {
                    let speaker_label = speaker_label.clone();
                    let path = buffer.clone();
                    let task_id = self.alloc_task_id();
                    self.active_tasks.insert(
                        task_id,
                        ActiveTask {
                            sentence_id: None,
                            attempt_id: None,
                            step: "ingest".to_string(),
                        },
                    );
                    let _ = self.backend_cmd_tx.send(BackendCmd::RunIngest {
                        task_id,
                        audio_path: path,
                        speaker_label,
                        source_id: None,
                    });
                    self.flash("Ingesting file…", FlashLevel::Info);
                }
            }
        }

        self.input_state = InputState::default();
    }

    fn process_input_cancel(&mut self) {
        self.input_state = InputState::default();
    }

    /// Handle raw keyboard input when the text input is active.
    /// This edits the buffer directly — character insertion, backspace,
    /// cursor movement. Enter/Esc trigger confirm/cancel.
    pub fn handle_input_key(&mut self, key: KeyEvent) {
        match &key.code {
            KeyCode::Enter => {
                self.process_input_confirm();
            }
            KeyCode::Esc => {
                self.process_input_cancel();
            }
            KeyCode::Char(c) => {
                let cursor = self.input_state.cursor.min(self.input_state.buffer.len());
                self.input_state.buffer.insert(cursor, *c);
                self.input_state.cursor = cursor + c.len_utf8();
            }
            KeyCode::Backspace => {
                let cursor = self.input_state.cursor;
                if cursor > 0 && !self.input_state.buffer.is_empty() {
                    let prev = self
                        .input_state
                        .buffer
                        .floor_char_boundary(cursor.saturating_sub(1));
                    self.input_state.buffer.remove(prev);
                    self.input_state.cursor = prev;
                }
            }
            KeyCode::Delete => {
                let cursor = self.input_state.cursor;
                if cursor < self.input_state.buffer.len() {
                    self.input_state.buffer.remove(cursor);
                }
            }
            KeyCode::Left => {
                if self.input_state.cursor > 0 {
                    self.input_state.cursor = self
                        .input_state
                        .buffer
                        .floor_char_boundary(self.input_state.cursor.saturating_sub(1));
                }
            }
            KeyCode::Right => {
                if self.input_state.cursor < self.input_state.buffer.len() {
                    self.input_state.cursor = self
                        .input_state
                        .buffer
                        .ceil_char_boundary(self.input_state.cursor + 1);
                }
            }
            KeyCode::Home => {
                self.input_state.cursor = 0;
            }
            KeyCode::End => {
                self.input_state.cursor = self.input_state.buffer.len();
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Confirm dialog handling
    // -----------------------------------------------------------------------

    fn process_confirm(&mut self) {
        let action = match self.confirm_state.take() {
            Some(d) => d.action,
            None => return,
        };

        match &action {
            ConfirmAction::DeleteSentence { sentence_id } => {
                self.cancel_sentence_pipeline(sentence_id);
                self.project.sentences.retain(|s| s.id != *sentence_id);
                self.dirty = true;
                self.sync_list_states();
            }
            ConfirmAction::DeleteSource { source_id } => {
                self.project.sources.retain(|s| s.source_id != *source_id);
                self.dirty = true;
            }
            ConfirmAction::DeleteSpeaker { speaker_id } => {
                self.project
                    .speakers
                    .retain(|s| s.speaker_id != *speaker_id);
                self.dirty = true;
            }
            ConfirmAction::DeleteAttempt {
                sentence_id,
                attempt_id,
            } => {
                if let Some(sentence) = self.project.sentence_mut(sentence_id) {
                    sentence.attempts.retain(|a| a.id != *attempt_id);
                    if sentence.selected_attempt_idx >= Some(sentence.attempts.len()) {
                        sentence.selected_attempt_idx = if sentence.attempts.is_empty() {
                            None
                        } else {
                            Some(sentence.attempts.len() - 1)
                        };
                    }
                    self.dirty = true;
                }
            }
            ConfirmAction::NewProject => {
                let task_ids: Vec<u64> = self.active_tasks.keys().copied().collect();
                for tid in task_ids {
                    let _ = self
                        .backend_cmd_tx
                        .send(BackendCmd::Cancel { task_id: tid });
                }
                self.active_tasks.clear();
                self.progress = None;
                self.project = Project::new(String::new());
                self.project_path = None;
                self.dirty = false;
                self.sync_list_states();
            }
            ConfirmAction::Quit => {
                self.should_quit = true;
            }
        }
    }

    fn process_confirm_cancel(&mut self) {
        self.confirm_state = None;
    }

    // -----------------------------------------------------------------------
    // Pipeline management
    // -----------------------------------------------------------------------

    fn run_pipeline(&mut self, sentence_id: String) {
        let text = match self.project.sentence(&sentence_id) {
            Some(s) => s.text.clone(),
            None => return,
        };

        let speaker_label = self
            .project
            .sentence(&sentence_id)
            .map(|s| s.speaker_label.clone())
            .unwrap_or_default();

        let attempt_id = Project::generate_attempt_id();
        let task_id = self.alloc_task_id();

        let tts_wav = self
            .data_dir
            .join("cache")
            .join(format!("tts_{}.wav", attempt_id))
            .to_string_lossy()
            .to_string();
        let plan_path = self
            .data_dir
            .join("cache")
            .join(format!("plan_{}.json", attempt_id))
            .to_string_lossy()
            .to_string();
        let output_wav = self
            .data_dir
            .join("cache")
            .join(format!("out_{}.wav", attempt_id))
            .to_string_lossy()
            .to_string();

        let n_candidates = self.project.global_params.n_candidates;
        let keep_candidates = self.project.global_params.keep_candidates;
        let lambda_dur = self.project.global_params.lambda_dur;
        let lambda_cut = self.project.global_params.lambda_cut;
        let lambda_contiguity = self.project.global_params.lambda_contiguity;

        let attempt = Attempt {
            id: attempt_id.clone(),
            tts_wav: tts_wav.clone(),
            candidate_index: 0,
            plan_path: plan_path.clone(),
            output_wav: output_wav.clone(),
            lambda_dur,
            lambda_cut,
            lambda_contiguity,
            n_candidates,
            keep_candidates,
            candidates: Vec::new(),
            status: AttemptStatus {
                synth: StepStatus::Running,
                ..Default::default()
            },
            error: None,
            metrics: None,
            selected: false,
        };

        if let Some(sentence) = self.project.sentence_mut(&sentence_id) {
            sentence.attempts.push(attempt);
            sentence.selected_attempt_idx = Some(sentence.attempts.len() - 1);
        }

        self.active_tasks.insert(
            task_id,
            ActiveTask {
                sentence_id: Some(sentence_id),
                attempt_id: Some(attempt_id.clone()),
                step: "synth".to_string(),
            },
        );

        let cmd = BackendCmd::RunSynth {
            task_id,
            sentence_id: String::new(),
            attempt_id: attempt_id.clone(),
            text,
            speaker_label,
            out_wav: tts_wav,
            n_candidates,
            keep_candidates,
        };

        self.backend_cmd_tx.send(cmd).ok();
        self.dirty = true;
    }

    fn cancel_sentence_pipeline(&mut self, sentence_id: &str) {
        let task_ids: Vec<u64> = self
            .active_tasks
            .iter()
            .filter(|(_, t)| t.sentence_id.as_deref() == Some(sentence_id))
            .map(|(id, _)| *id)
            .collect();

        for tid in task_ids {
            let _ = self
                .backend_cmd_tx
                .send(BackendCmd::Cancel { task_id: tid });
            self.active_tasks.remove(&tid);
        }

        if let Some(sentence) = self.project.sentence_mut(sentence_id) {
            for attempt in &mut sentence.attempts {
                if attempt.status.synth == StepStatus::Running {
                    attempt.status.synth = StepStatus::NotStarted;
                }
                if attempt.status.match_ == StepStatus::Running {
                    attempt.status.match_ = StepStatus::NotStarted;
                }
                if attempt.status.render == StepStatus::Running {
                    attempt.status.render = StepStatus::NotStarted;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Pipeline step helpers (no mutable borrow on project.sentences)
    // -----------------------------------------------------------------------

    fn send_match_step(
        &mut self,
        sid: &str,
        attempt_id: &str,
        tts_wav: &str,
        plan_path: &str,
        text: &str,
        speaker_label: &str,
        target_speaker_label: Option<&str>,
        lambda_dur: f64,
        lambda_cut: f64,
        lambda_contiguity: f64,
    ) {
        let task_id = self.alloc_task_id();

        if let Some(sentence) = self.project.sentence_mut(sid) {
            if let Some(attempt) = sentence.attempts.iter_mut().find(|a| a.id == attempt_id) {
                attempt.status.match_ = StepStatus::Running;
            }
        }

        self.active_tasks.insert(
            task_id,
            ActiveTask {
                sentence_id: Some(sid.to_string()),
                attempt_id: Some(attempt_id.to_string()),
                step: "match".to_string(),
            },
        );

        let cmd = BackendCmd::RunMatch {
            task_id,
            sentence_id: sid.to_string(),
            attempt_id: attempt_id.to_string(),
            speaker_label: speaker_label.to_string(),
            tts_wav: tts_wav.to_string(),
            text: text.to_string(),
            plan_out: plan_path.to_string(),
            lambda_dur,
            lambda_cut,
            lambda_contiguity,
            target_speaker_label: target_speaker_label.map(|s| s.to_string()),
        };

        self.backend_cmd_tx.send(cmd).ok();
    }

    fn send_render_step(&mut self, sid: &str, attempt_id: &str, plan_path: &str, output_wav: &str) {
        let task_id = self.alloc_task_id();

        if let Some(sentence) = self.project.sentence_mut(sid) {
            if let Some(attempt) = sentence.attempts.iter_mut().find(|a| a.id == attempt_id) {
                attempt.status.render = StepStatus::Running;
            }
        }

        self.active_tasks.insert(
            task_id,
            ActiveTask {
                sentence_id: Some(sid.to_string()),
                attempt_id: Some(attempt_id.to_string()),
                step: "render".to_string(),
            },
        );

        let cmd = BackendCmd::RunRender {
            task_id,
            sentence_id: sid.to_string(),
            attempt_id: attempt_id.to_string(),
            plan_path: plan_path.to_string(),
            out_wav: output_wav.to_string(),
            crossfade_ms: self.project.global_params.crossfade_ms,
        };

        self.backend_cmd_tx.send(cmd).ok();
    }

    // -----------------------------------------------------------------------
    // Handle backend events
    // -----------------------------------------------------------------------

    fn apply_task_result(&mut self, sid: &str, aid: &str, step: &str, result: &serde_json::Value) {
        let mut next_action: Option<NextStep> = None;

        {
            let sentence = match self.project.sentence_mut(sid) {
                Some(s) => s,
                None => return,
            };

            let attempt = match sentence.attempts.iter_mut().find(|a| a.id == aid) {
                Some(a) => a,
                None => return,
            };

            match step {
                "synth" => {
                    attempt.status.synth = StepStatus::Done;
                    attempt.tts_wav = result["output"]
                        .as_str()
                        .unwrap_or(&attempt.tts_wav)
                        .to_string();

                    if let Some(cands) = result["candidates"].as_array() {
                        let mut candidates: Vec<CandidateInfo> = Vec::new();
                        for c in cands {
                            candidates.push(CandidateInfo {
                                index: c["index"].as_u64().unwrap_or(0) as usize,
                                path: c["path"].as_str().unwrap_or("").to_string(),
                                cer: c["cer"].as_f64().unwrap_or(0.0),
                                duration_s: c["duration_s"].as_f64().unwrap_or(0.0),
                            });
                        }
                        candidates.sort_by(|a, b| {
                            a.cer
                                .partial_cmp(&b.cer)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                        if let Some(best) = candidates.first() {
                            attempt.candidate_index = best.index;
                        }
                        attempt.candidates = candidates;
                    } else {
                        let dur = result["duration_s"].as_f64().unwrap_or(0.0);
                        attempt.candidates = vec![CandidateInfo {
                            index: 0,
                            path: attempt.tts_wav.clone(),
                            cer: 0.0,
                            duration_s: dur,
                        }];
                    }

                    self.dirty = true;

                    next_action = Some(NextStep::Match {
                        sid: sid.to_string(),
                        tts_wav: attempt.tts_wav.clone(),
                        plan_path: attempt.plan_path.clone(),
                        attempt_id: attempt.id.clone(),
                        lambda_dur: attempt.lambda_dur,
                        lambda_cut: attempt.lambda_cut,
                        lambda_contiguity: attempt.lambda_contiguity,
                        text: sentence.text.clone(),
                        speaker_label: sentence.speaker_label.clone(),
                        target_speaker_label: sentence.target_speaker_label.clone(),
                    });
                }
                "match" => {
                    attempt.status.match_ = StepStatus::Done;
                    attempt.plan_path = result["plan_path"]
                        .as_str()
                        .unwrap_or(&attempt.plan_path)
                        .to_string();
                    self.dirty = true;

                    next_action = Some(NextStep::Render {
                        sid: sid.to_string(),
                        attempt_id: attempt.id.clone(),
                        plan_path: attempt.plan_path.clone(),
                        output_wav: attempt.output_wav.clone(),
                    });
                }
                "render" => {
                    attempt.status.render = StepStatus::Done;
                    attempt.output_wav = result["output"]
                        .as_str()
                        .unwrap_or(&attempt.output_wav)
                        .to_string();

                    if !result["metrics"].is_null() {
                        let metrics = &result["metrics"];
                        attempt.metrics = Some(Metrics {
                            coverage: metrics["coverage"].as_f64().unwrap_or(0.0),
                            silence_ratio: metrics["silence_ratio"].as_f64().unwrap_or(0.0),
                            wer: metrics["wer"].as_f64().unwrap_or(0.0),
                            speaker_cos: metrics["speaker_cos"].as_f64().unwrap_or(0.0),
                            tts_cos: metrics["tts_cos"].as_f64().unwrap_or(0.0),
                            boundary_disc: metrics["boundary_disc"].as_f64().unwrap_or(0.0),
                            n_spans: metrics["n_spans"].as_u64().unwrap_or(0) as u32,
                            out_dur_s: metrics["out_dur_s"].as_f64().unwrap_or(0.0),
                        });
                    }

                    self.dirty = true;

                    if self.dirty {
                        if let Some(ref path) = self.project_path.clone() {
                            let _ = self.project.save(path);
                            self.dirty = false;
                        }
                    }
                }
                _ => {}
            }
        }

        match next_action {
            Some(NextStep::Match {
                sid,
                tts_wav,
                plan_path,
                attempt_id,
                lambda_dur,
                lambda_cut,
                lambda_contiguity,
                text,
                speaker_label,
                target_speaker_label,
            }) => {
                self.send_match_step(
                    &sid,
                    &attempt_id,
                    &tts_wav,
                    &plan_path,
                    &text,
                    &speaker_label,
                    target_speaker_label.as_deref(),
                    lambda_dur,
                    lambda_cut,
                    lambda_contiguity,
                );
            }
            Some(NextStep::Render {
                sid,
                attempt_id,
                plan_path,
                output_wav,
            }) => {
                self.send_render_step(&sid, &attempt_id, &plan_path, &output_wav);
            }
            None => {}
        }
    }

    pub fn handle_backend_event(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::TaskStarted { step, .. } => {
                self.progress = Some(ProgressInfo {
                    step,
                    percent: 0,
                    label: String::new(),
                });
            }
            BackendEvent::Progress {
                step,
                percent,
                label,
                ..
            } => {
                self.progress = Some(ProgressInfo {
                    step,
                    percent: percent as u16,
                    label,
                });
            }
            BackendEvent::TaskDone { task_id, result } => {
                let task = self.active_tasks.remove(&task_id);
                if let Some(ref task) = task {
                    if let Some(ref sid) = task.sentence_id {
                        if let Some(ref aid) = task.attempt_id {
                            self.apply_task_result(sid, aid, &task.step, &result);
                        }
                    } else {
                        // Non-sentence tasks: ingest, index, diarize, clone
                        match task.step.as_str() {
                            "ingest" | "yt_ingest" => {
                                let source_id = result["source_id"].as_i64().unwrap_or(0);
                                if source_id <= 0 {
                                    self.flash("Ingest failed: invalid source_id", FlashLevel::Error);
                                    return;
                                }
                                if self.project.sources.iter().any(|s| s.source_id == source_id) {
                                    self.flash("Ingest failed: duplicate source_id", FlashLevel::Error);
                                    return;
                                }
                                let speaker_id = result["speaker_id"].as_i64().unwrap_or(0);
                                let label = result
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("source");
                                let path = result["audio_path"].as_str().unwrap_or("");
                                let video_path =
                                    result["video_path"].as_str().map(|s| s.to_string());
                                let duration_ms = result["duration_ms"].as_i64().unwrap_or(0);
                                let source = ProjectSource {
                                    source_id,
                                    label: label.to_string(),
                                    speaker_id,
                                    path: path.to_string(),
                                    original_path: String::new(),
                                    video_path,
                                    duration_ms,
                                    indexed: false,
                                    diarized: false,
                                };
                                self.project.sources.push(source);
                                self.dirty = true;
                                self.sync_list_states();
                                self.sync_speakers_from_db();
                                self.flash(
                                    &format!("Added source: {}", label),
                                    FlashLevel::Success,
                                );
                            }
                            "index" => {
                                if let Some(source_id) = result["source_id"].as_i64() {
                                    if let Some(source) = self
                                        .project
                                        .sources
                                        .iter_mut()
                                        .find(|s| s.source_id == source_id)
                                    {
                                        source.indexed = true;
                                    }
                                    self.dirty = true;
                                    self.flash("Indexing complete", FlashLevel::Success);
                                    self.sync_speakers_from_db();
                                }
                            }
                            "diarize" => {
                                if let Some(source_id) = result["source_id"].as_i64() {
                                    if let Some(source) = self
                                        .project
                                        .sources
                                        .iter_mut()
                                        .find(|s| s.source_id == source_id)
                                    {
                                        source.diarized = true;
                                    }
                                    self.dirty = true;
                                    self.flash("Diarization complete", FlashLevel::Success);
                                    self.sync_speakers_from_db();
                                }
                            }
                            "clone" => {
                                let speaker_id = result["speaker_id"].as_i64();
                                let ref_wav = result["ref_wav_path"].as_str().map(|s| s.to_string());
                                if let Some(sid) = speaker_id {
                                    if let Some(speaker) = self
                                        .project
                                        .speakers
                                        .iter_mut()
                                        .find(|s| s.speaker_id == sid)
                                    {
                                        if let Some(ref path) = ref_wav {
                                            speaker.ref_wav_path = Some(path.clone());
                                        }
                                    }
                                    self.dirty = true;
                                    self.flash("Clone complete", FlashLevel::Success);
                                    self.sync_speakers_from_db();
                                }
                            }
                            "render_video" => {
                                let output = result["output"]
                                    .as_str()
                                    .unwrap_or("video.mp4");
                                self.flash(
                                    &format!("Exported: {}", output),
                                    FlashLevel::Success,
                                );
                            }
                            "reconcile" => {
                                self.sync_speakers_from_db();
                                self.flash("Reconcile complete", FlashLevel::Success);
                            }
                            _ => {}
                        }
                    }
                }
                self.progress = None;
            }
            BackendEvent::TaskError {
                task_id,
                code: _,
                message,
            } => {
                let task = self.active_tasks.remove(&task_id);
                if let Some(task) = task {
                    if let Some(ref sid) = task.sentence_id {
                        if let Some(ref aid) = task.attempt_id {
                            if let Some(sentence) = self.project.sentence_mut(sid) {
                                if let Some(attempt) =
                                    sentence.attempts.iter_mut().find(|a| a.id == *aid)
                                {
                                    match task.step.as_str() {
                                        "synth" => attempt.status.synth = StepStatus::Error,
                                        "match" => attempt.status.match_ = StepStatus::Error,
                                        "render" => attempt.status.render = StepStatus::Error,
                                        _ => {}
                                    }
                                    attempt.error = Some(crate::project::BackendError {
                                        code: "INTERNAL".to_string(),
                                        message: message.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
                self.progress = None;
                self.flash(&message, FlashLevel::Error);
            }
            BackendEvent::TaskCancelled { task_id } => {
                self.active_tasks.remove(&task_id);
                self.progress = None;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Player preview helpers
    // -----------------------------------------------------------------------

    fn preview_span(&mut self, span_idx: usize) -> Result<()> {
        let attempt = match self.selected_attempt() {
            Some(a) => a.clone(),
            None => {
                self.flash("No attempt selected", FlashLevel::Error);
                return Ok(());
            }
        };

        let plan_data = match std::fs::read_to_string(&attempt.plan_path) {
            Ok(d) => d,
            Err(_) => {
                self.flash("Plan file not found", FlashLevel::Error);
                return Ok(());
            }
        };

        let plan: serde_json::Value = match serde_json::from_str(&plan_data) {
            Ok(p) => p,
            Err(_) => {
                self.flash("Failed to parse plan", FlashLevel::Error);
                return Ok(());
            }
        };

        let spans = match plan["spans"].as_array() {
            Some(s) => s,
            None => {
                self.flash("No spans in plan", FlashLevel::Error);
                return Ok(());
            }
        };

        let idx = span_idx.saturating_sub(1);
        let span = match spans.get(idx) {
            Some(s) => s,
            None => {
                self.flash("Span index out of range", FlashLevel::Error);
                return Ok(());
            }
        };

        let source_id = span["source_id"].as_i64().unwrap_or(0);
        let start_ms = span["start_ms"].as_f64().unwrap_or(0.0);
        let end_ms = span["end_ms"].as_f64().unwrap_or(0.0);

        let source = self
            .project
            .sources
            .iter()
            .find(|s| s.source_id == source_id);

        let source_path = match source {
            Some(s) => s.path.clone(),
            None => {
                self.flash("Source not found in project", FlashLevel::Error);
                return Ok(());
            }
        };

        let start_sec = start_ms / 1000.0;
        let length_sec = (end_ms - start_ms) / 1000.0;

        let handle =
            MpvHandle::play_segment(Path::new(&source_path), start_sec, length_sec.max(0.1))?;

        self.mpv = Some(handle);
        self.previewing_span = Some(span_idx);
        Ok(())
    }

    fn preview_output(&mut self) -> Result<()> {
        let attempt = match self.selected_attempt() {
            Some(a) => a.clone(),
            None => {
                self.flash("No attempt selected", FlashLevel::Error);
                return Ok(());
            }
        };

        if attempt.output_wav.is_empty() || !Path::new(&attempt.output_wav).exists() {
            self.flash("Output file not found", FlashLevel::Error);
            return Ok(());
        }

        let handle = MpvHandle::play(Path::new(&attempt.output_wav))?;
        self.mpv = Some(handle);
        self.previewing_span = None;
        self.playing_label = Some("Playing output".to_string());
        self.flash("Playing output", FlashLevel::Info);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Param adjustment helpers
    // -----------------------------------------------------------------------

    fn adjust_param_f64(&mut self, increase: bool, step: f64) {
        let delta: f64 = if increase { step } else { -step };

        let p = &mut self.project.global_params;
        match self.param_index {
            0 => p.lambda_dur = (p.lambda_dur + delta).clamp(0.0, 1.0),
            1 => p.lambda_cut = (p.lambda_cut + delta).clamp(0.0, 0.5),
            2 => p.lambda_contiguity = (p.lambda_contiguity + delta).clamp(0.0, 0.5),
            3 => {
                let new_val = ((p.n_candidates as f64 + delta).max(1.0) as u32).min(20);
                p.n_candidates = new_val;
                if p.keep_candidates > p.n_candidates {
                    p.keep_candidates = p.n_candidates;
                }
            }
            4 => {
                let new_val = (p.keep_candidates as f64 + delta).max(0.0) as u32;
                p.keep_candidates = new_val.min(p.n_candidates);
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn adjust_param_u32(&mut self, increase: bool, step: u32) {
        let p = &mut self.project.global_params;
        match self.param_index {
            3 => {
                p.n_candidates = if increase {
                    p.n_candidates.saturating_add(step)
                } else {
                    p.n_candidates.saturating_sub(step)
                }
                .max(1)
                .min(20);
                if p.keep_candidates > p.n_candidates {
                    p.keep_candidates = p.n_candidates;
                }
            }
            4 => {
                p.keep_candidates = if increase {
                    p.keep_candidates.saturating_add(step)
                } else {
                    p.keep_candidates.saturating_sub(step)
                };
                if p.keep_candidates > p.n_candidates {
                    p.keep_candidates = p.n_candidates;
                }
            }
            5 => {
                p.crossfade_ms = if increase {
                    p.crossfade_ms.saturating_add(step)
                } else {
                    p.crossfade_ms.saturating_sub(step)
                };
            }
            _ => {}
        }
        self.dirty = true;
    }

    // -----------------------------------------------------------------------
    // Main dispatch
    // -----------------------------------------------------------------------

    pub fn dispatch(&mut self, action: Action) {
        match &action {
            Action::Noop => return,
            Action::Quit => {
                if self.dirty {
                    self.confirm_state = Some(ConfirmDialog {
                        message: "Unsaved changes. Quit anyway?".to_string(),
                        action: ConfirmAction::Quit,
                    });
                } else {
                    self.should_quit = true;
                }
                return;
            }
            Action::Save => {
                if let Err(e) = self.save_project() {
                    self.flash(&format!("Save failed: {}", e), FlashLevel::Error);
                }
                return;
            }
            Action::SaveAs => {
                let default_path = self
                    .project_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| {
                        self.data_dir.join(DEFAULT_PROJECT_FILENAME).to_string_lossy().to_string()
                    });
                self.input_state = InputState {
                    active: true,
                    prompt: "Save as:".to_string(),
                    buffer: default_path,
                    cursor: 0,
                    action: InputAction::SaveAsPath,
                };
                return;
            }
            Action::OpenHelp => {
                self.modal = Some(Modal::Help);
                return;
            }
            Action::Back if self.modal.is_some() => {
                self.modal = None;
                return;
            }
            Action::PlayPause => {
                if let Some(ref mut mpv) = self.mpv {
                    let _ = mpv.toggle_pause();
                }
                return;
            }
            Action::Stop => {
                if let Some(ref mut mpv) = self.mpv {
                    let _ = mpv.stop();
                }
                self.mpv = None;
                self.previewing_span = None;
                self.playing_label = None;
                return;
            }
            Action::SeekForward => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.seek(5.0);
                }
                return;
            }
            Action::SeekBack => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.seek(-5.0);
                }
                return;
            }
            Action::SeekForwardSmall => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.seek(1.0);
                }
                return;
            }
            Action::SeekBackSmall => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.seek(-1.0);
                }
                return;
            }
            Action::VolumeUp => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.volume_up();
                }
                return;
            }
            Action::VolumeDown => {
                if let Some(ref mpv) = self.mpv {
                    let _ = mpv.volume_down();
                }
                return;
            }
            _ => {}
        }

        if self.confirm_state.is_some() {
            match &action {
                Action::Confirm => self.process_confirm(),
                Action::Cancel | Action::Back | Action::Quit => self.process_confirm_cancel(),
                _ => {}
            }
            return;
        }

        if self.input_state.active {
            match &action {
                Action::Confirm => self.process_input_confirm(),
                Action::Cancel | Action::Back => self.process_input_cancel(),
                Action::Noop => {}
                _ => {
                    self.process_input_cancel();
                    self.dispatch(action);
                }
            }
            return;
        }

        if let Some(modal) = self.modal {
            self.dispatch_modal(modal, action);
            return;
        }

        match self.focus {
            Focus::Sentences => self.dispatch_sentences(action),
            Focus::Attempt => self.dispatch_attempt(action),
        }
    }

    fn dispatch_modal(&mut self, modal: Modal, action: Action) {
        match modal {
            Modal::Help => {
                self.modal = None;
            }
            Modal::Sources => match &action {
                Action::Up => {
                    let n = self.project.sources.len();
                    if n > 0 {
                        let sel = self
                            .source_list_state
                            .selected()
                            .map(|s| s.saturating_sub(1))
                            .unwrap_or(0);
                        self.source_list_state.select(Some(sel));
                    }
                }
                Action::Down => {
                    let n = self.project.sources.len();
                    if n > 0 {
                        let sel = self
                            .source_list_state
                            .selected()
                            .map(|s| (s + 1).min(n - 1))
                            .unwrap_or(0);
                        self.source_list_state.select(Some(sel));
                    }
                }
                Action::Top => {
                    if !self.project.sources.is_empty() {
                        self.source_list_state.select(Some(0));
                    }
                }
                Action::Bottom => {
                    let n = self.project.sources.len();
                    if n > 0 {
                        self.source_list_state.select(Some(n - 1));
                    }
                }
                Action::AddSource => {
                    let speaker_label = self
                        .project
                        .speakers
                        .first()
                        .map(|s| s.label.clone())
                        .unwrap_or_default();
                    self.input_state = InputState {
                        active: true,
                        prompt: "Audio file path:".to_string(),
                        buffer: String::new(),
                        cursor: 0,
                        action: InputAction::AddSource { speaker_label },
                    };
                }
                Action::AddSourceUrl => {
                    let speaker_label = self
                        .project
                        .speakers
                        .first()
                        .map(|s| s.label.clone())
                        .unwrap_or_default();
                    self.input_state = InputState {
                        active: true,
                        prompt: "YouTube / audio URL:".to_string(),
                        buffer: String::new(),
                        cursor: 0,
                        action: InputAction::UrlIngest { speaker_label },
                    };
                }
                Action::DeleteSource => {
                    let source_id = self
                        .source_list_state
                        .selected()
                        .and_then(|idx| self.project.sources.get(idx).map(|s| s.source_id));

                    if let Some(sid) = source_id {
                        self.confirm_state = Some(ConfirmDialog {
                            message: format!("Delete source {}?", sid),
                            action: ConfirmAction::DeleteSource { source_id: sid },
                        });
                    }
                }
                Action::AssignSpeaker => {
                    let speakers: Vec<(i64, String)> = self
                        .project
                        .speakers
                        .iter()
                        .map(|s| (s.speaker_id, s.label.clone()))
                        .collect();
                    if speakers.len() > 1 {
                        if let Some(idx) = self.source_list_state.selected() {
                            if let Some(source) = self.project.sources.get(idx) {
                                let current_sid = source.speaker_id;
                                let pos = speakers
                                    .iter()
                                    .position(|(id, _)| *id == current_sid)
                                    .unwrap_or(0);
                                let next = (pos + 1) % speakers.len();
                                let new_id = speakers[next].0;
                                let new_label = &speakers[next].1;
                                if let Some(source) = self.project.sources.get_mut(idx) {
                                    source.speaker_id = new_id;
                                    self.dirty = true;
                                    self.flash(
                                        &format!("Speaker: {}", new_label),
                                        FlashLevel::Info,
                                    );
                                }
                            }
                        }
                    }
                }
                Action::RenameSource => {
                    let info = self.source_list_state.selected().and_then(|idx| {
                        self.project
                            .sources
                            .get(idx)
                            .map(|s| (s.source_id, s.label.clone()))
                    });

                    if let Some((sid, label)) = info {
                        self.input_state = InputState {
                            active: true,
                            prompt: "New source name:".to_string(),
                            buffer: label.clone(),
                            cursor: label.len(),
                            action: InputAction::RenameSource { source_id: sid },
                        };
                    }
                }
                Action::IndexSource => {
                    let source_id = self
                        .source_list_state
                        .selected()
                        .and_then(|idx| self.project.sources.get(idx).map(|s| s.source_id));

                    if let Some(sid) = source_id {
                        let sid_val = self
                            .project
                            .sources
                            .iter()
                            .find(|s| s.source_id == sid)
                            .map(|s| s.speaker_id)
                            .unwrap_or(0);
                        let speaker_label = self
                            .project
                            .speakers
                            .iter()
                            .find(|s| s.speaker_id == sid_val)
                            .map(|s| s.label.clone())
                            .unwrap_or_default();
                        let task_id = self.alloc_task_id();
                        self.active_tasks.insert(
                            task_id,
                            ActiveTask {
                                sentence_id: None,
                                attempt_id: None,
                                step: "index".to_string(),
                            },
                        );
                        let _ = self.backend_cmd_tx.send(BackendCmd::RunIndex {
                            task_id,
                            source_id: sid,
                            speaker_label,
                        });
                    }
                }
                Action::DiarizeSource => {
                    let source_id = self
                        .source_list_state
                        .selected()
                        .and_then(|idx| self.project.sources.get(idx).map(|s| s.source_id));

                    if let Some(sid) = source_id {
                        let task_id = self.alloc_task_id();
                        self.active_tasks.insert(
                            task_id,
                            ActiveTask {
                                sentence_id: None,
                                attempt_id: None,
                                step: "diarize".to_string(),
                            },
                        );
                        let _ = self
                            .backend_cmd_tx
                            .send(BackendCmd::RunDiarize {
                                task_id,
                                source_id: sid,
                            });
                        self.flash("Diarization started...", FlashLevel::Info);
                    }
                }
                Action::IngestSource => {
                    let speaker_label = self
                        .source_list_state
                        .selected()
                        .and_then(|idx| self.project.sources.get(idx))
                        .and_then(|s| {
                            self.project.speakers.iter().find(|sp| sp.speaker_id == s.speaker_id)
                        })
                        .map(|sp| sp.label.clone())
                        .unwrap_or_default();
                    self.input_state = InputState {
                        active: true,
                        prompt: "Audio file path:".to_string(),
                        buffer: String::new(),
                        cursor: 0,
                        action: InputAction::FileIngest { speaker_label },
                    };
                }
                Action::Reconcile => {
                    let task_id = self.alloc_task_id();
                    self.active_tasks.insert(
                        task_id,
                        ActiveTask {
                            sentence_id: None,
                            attempt_id: None,
                            step: "reconcile".to_string(),
                        },
                    );
                    let _ = self.backend_cmd_tx.send(BackendCmd::RunReconcile { task_id });
                    self.flash("Reconciling...", FlashLevel::Info);
                }
                Action::Back => self.modal = None,
                _ => {}
            },
            Modal::Speakers => match &action {
                Action::Up => {
                    let n = self.project.speakers.len();
                    if n > 0 {
                        let sel = self
                            .speaker_list_state
                            .selected()
                            .map(|s| s.saturating_sub(1))
                            .unwrap_or(0);
                        self.speaker_list_state.select(Some(sel));
                    }
                }
                Action::Down => {
                    let n = self.project.speakers.len();
                    if n > 0 {
                        let sel = self
                            .speaker_list_state
                            .selected()
                            .map(|s| (s + 1).min(n - 1))
                            .unwrap_or(0);
                        self.speaker_list_state.select(Some(sel));
                    }
                }
                Action::Top => {
                    if !self.project.speakers.is_empty() {
                        self.speaker_list_state.select(Some(0));
                    }
                }
                Action::Bottom => {
                    let n = self.project.speakers.len();
                    if n > 0 {
                        self.speaker_list_state.select(Some(n - 1));
                    }
                }
                Action::AddSpeaker => {
                    self.input_state = InputState {
                        active: true,
                        prompt: "Speaker label:".to_string(),
                        buffer: String::new(),
                        cursor: 0,
                        action: InputAction::AddSpeaker,
                    };
                }
                Action::DeleteSpeaker => {
                    let speaker_id = self
                        .speaker_list_state
                        .selected()
                        .and_then(|idx| self.project.speakers.get(idx).map(|s| s.speaker_id));

                    if let Some(spk_id) = speaker_id {
                        self.confirm_state = Some(ConfirmDialog {
                            message: format!("Delete speaker {}?", spk_id),
                            action: ConfirmAction::DeleteSpeaker { speaker_id: spk_id },
                        });
                    }
                }
                Action::CloneSpeaker => {
                    let speaker_label = self
                        .speaker_list_state
                        .selected()
                        .and_then(|idx| self.project.speakers.get(idx).map(|s| s.label.clone()));

                    if let Some(label) = speaker_label {
                        let speaker_id = self
                            .project
                            .speakers
                            .iter()
                            .find(|s| s.label == label)
                            .map(|s| s.speaker_id);
                        let ref_source = speaker_id.and_then(|sid| {
                            self.project
                                .sources
                                .iter()
                                .find(|src| src.speaker_id == sid)
                                .map(|src| src.path.clone())
                        });
                        let task_id = self.alloc_task_id();
                        self.active_tasks.insert(
                            task_id,
                            ActiveTask {
                                sentence_id: None,
                                attempt_id: None,
                                step: "clone".to_string(),
                            },
                        );
                        let _ = self.backend_cmd_tx.send(BackendCmd::RunClone {
                            task_id,
                            speaker_label: label,
                            ref_wav: ref_source,
                        });
                        self.flash("Cloning speaker...", FlashLevel::Info);
                    }
                }
                Action::PreviewSpeaker => {
                    if let Some(idx) = self.speaker_list_state.selected() {
                        if let Some(spk) = self.project.speakers.get(idx) {
                            if let Some(ref path) = spk.ref_wav_path {
                                if std::path::Path::new(path).exists() {
                                    match crate::player::MpvHandle::play(
                                        std::path::Path::new(path),
                                    ) {
                                        Ok(handle) => {
                                            self.mpv = Some(handle);
                                        }
                                        Err(e) => {
                                            self.flash(
                                                &format!("Preview failed: {}", e),
                                                FlashLevel::Error,
                                            );
                                        }
                                    }
                                } else {
                                    self.flash(
                                        "No reference clip file found",
                                        FlashLevel::Error,
                                    );
                                }
                            } else {
                                self.flash("No reference clip", FlashLevel::Info);
                            }
                        }
                    }
                }
                Action::RenameSpeaker => {
                    let speaker_id = self
                        .speaker_list_state
                        .selected()
                        .and_then(|idx| self.project.speakers.get(idx).map(|s| s.speaker_id));
                    if let Some(sid) = speaker_id {
                        let label = self
                            .project
                            .speakers
                            .iter()
                            .find(|s| s.speaker_id == sid)
                            .map(|s| s.label.clone())
                            .unwrap_or_default();
                        let cursor = label.len();
                        self.input_state = InputState {
                            active: true,
                            prompt: "Rename speaker:".to_string(),
                            buffer: label,
                            cursor,
                            action: InputAction::RenameSpeaker { speaker_id: sid },
                        };
                    }
                }
                Action::Back => self.modal = None,
                _ => {}
            },
            Modal::Params => match &action {
                Action::Up => {
                    if self.param_index > 0 {
                        self.param_index -= 1;
                    }
                }
                Action::Down => {
                    if self.param_index < 5 {
                        self.param_index += 1;
                    }
                }
                Action::Decrease => match self.param_index {
                    0 => self.adjust_param_f64(false, 0.01),
                    1 => self.adjust_param_f64(false, 0.005),
                    2 => self.adjust_param_f64(false, 0.001),
                    3 => self.adjust_param_u32(false, 1),
                    4 => self.adjust_param_u32(false, 1),
                    5 => self.adjust_param_u32(false, 1),
                    _ => {}
                },
                Action::Increase => match self.param_index {
                    0 => self.adjust_param_f64(true, 0.01),
                    1 => self.adjust_param_f64(true, 0.005),
                    2 => self.adjust_param_f64(true, 0.001),
                    3 => self.adjust_param_u32(true, 1),
                    4 => self.adjust_param_u32(true, 1),
                    5 => self.adjust_param_u32(true, 1),
                    _ => {}
                },
                Action::ResetParams => {
                    self.project.global_params = GlobalParams::default();
                    self.dirty = true;
                }
                Action::Confirm | Action::Back => self.modal = None,
                _ => {}
            },
            Modal::Export => match &action {
                Action::Up => {
                    let n = self.project.sentences.len();
                    if n > 0 {
                        let sel = self
                            .sentence_list_state
                            .selected()
                            .map(|s| s.saturating_sub(1))
                            .unwrap_or(0);
                        self.sentence_list_state.select(Some(sel));
                    }
                }
                Action::Down => {
                    let n = self.project.sentences.len();
                    if n > 0 {
                        let sel = self
                            .sentence_list_state
                            .selected()
                            .map(|s| (s + 1).min(n - 1))
                            .unwrap_or(0);
                        self.sentence_list_state.select(Some(sel));
                    }
                }
                Action::Top => {
                    if !self.project.sentences.is_empty() {
                        self.sentence_list_state.select(Some(0));
                    }
                }
                Action::Bottom => {
                    let n = self.project.sentences.len();
                    if n > 0 {
                        self.sentence_list_state.select(Some(n - 1));
                    }
                }
                Action::ToggleExport => {
                    if let Some(sentence) = self.selected_sentence_mut() {
                        sentence.export_selected = !sentence.export_selected;
                        self.dirty = true;
                    }
                }
                Action::ToggleAllOn => {
                    for s in &mut self.project.sentences {
                        if s.selected_attempt()
                            .map(|a| a.status.render == StepStatus::Done)
                            .unwrap_or(false)
                        {
                            s.export_selected = true;
                        }
                    }
                    self.dirty = true;
                }
                Action::ToggleAllOff => {
                    for s in &mut self.project.sentences {
                        s.export_selected = false;
                    }
                    self.dirty = true;
                }
                Action::ToggleVideo => {
                    self.export_video = !self.export_video;
                }
                Action::Confirm => {
                    let sentences: Vec<(String, String)> = self
                        .project
                        .sentences
                        .iter()
                        .filter(|s| s.export_selected)
                        .filter_map(|s| {
                            s.selected_attempt().and_then(|a| {
                                if a.status.render == StepStatus::Done && !a.plan_path.is_empty() {
                                    Some((s.id.clone(), a.plan_path.clone()))
                                } else {
                                    None
                                }
                            })
                        })
                        .collect();

                    if sentences.is_empty() {
                        self.flash("No rendered sentences selected for export", FlashLevel::Info);
                        self.modal = None;
                        return;
                    }

                    let n = sentences.len();
                    for (sid, plan_path) in sentences {
                        let out_video = self
                            .data_dir
                            .join("video")
                            .join(format!("{}.mp4", sid));
                        if let Some(parent) = out_video.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let task_id = self.alloc_task_id();
                        self.active_tasks.insert(
                            task_id,
                            ActiveTask {
                                sentence_id: Some(sid.clone()),
                                attempt_id: None,
                                step: "render_video".to_string(),
                            },
                        );
                        let _ = self.backend_cmd_tx.send(BackendCmd::RunRenderVideo {
                            task_id,
                            plan_path: plan_path.clone(),
                            out_video: out_video.to_string_lossy().to_string(),
                        });
                    }
                    self.flash(
                        &format!("Exporting {} sentence{}...", n, if n > 1 { "s" } else { "" }),
                        FlashLevel::Info,
                    );
                    self.modal = None;
                }
                Action::Back => self.modal = None,
                _ => {}
            },
        }
    }

    fn dispatch_sentences(&mut self, action: Action) {
        match &action {
            Action::Up => {
                let n = self.project.sentences.len();
                if n > 0 {
                    let sel = self
                        .sentence_list_state
                        .selected()
                        .map(|s| s.saturating_sub(1))
                        .unwrap_or(0);
                    self.sentence_list_state.select(Some(sel));
                }
            }
            Action::Down => {
                let n = self.project.sentences.len();
                if n > 0 {
                    let sel = self
                        .sentence_list_state
                        .selected()
                        .map(|s| (s + 1).min(n - 1))
                        .unwrap_or(0);
                    self.sentence_list_state.select(Some(sel));
                }
            }
            Action::Top => {
                if !self.project.sentences.is_empty() {
                    self.sentence_list_state.select(Some(0));
                }
            }
            Action::Bottom => {
                let n = self.project.sentences.len();
                if n > 0 {
                    self.sentence_list_state.select(Some(n - 1));
                }
            }
            Action::Tab => self.focus = Focus::Attempt,
            Action::AddSentence => {
                self.input_state = InputState {
                    active: true,
                    prompt: "New sentence text:".to_string(),
                    buffer: String::new(),
                    cursor: 0,
                    action: InputAction::AddSentence,
                };
            }
            Action::EditSentence => {
                if let Some(sentence) = self.selected_sentence() {
                    let text = sentence.text.clone();
                    let id = sentence.id.clone();
                    self.input_state = InputState {
                        active: true,
                        prompt: "Edit sentence:".to_string(),
                        buffer: text.clone(),
                        cursor: text.len(),
                        action: InputAction::EditSentence { sentence_id: id },
                    };
                }
            }
            Action::ChangeSpeaker => {
                if let Some(sid) = self.selected_sentence_id() {
                    let speaker_labels: Vec<String> = self
                        .project
                        .speakers
                        .iter()
                        .map(|s| s.label.clone())
                        .collect();
                    if speaker_labels.len() > 1 {
                        if let Some(sentence) = self.project.sentence_mut(&sid) {
                            let current = &sentence.speaker_label;
                            let pos = speaker_labels
                                .iter()
                                .position(|l| l == current)
                                .unwrap_or(0);
                            let next = (pos + 1) % speaker_labels.len();
                            sentence.speaker_label = speaker_labels[next].clone();
                            self.cancel_sentence_pipeline(&sid);
                            self.dirty = true;
                            self.flash(
                                &format!("Speaker: {}", speaker_labels[next]),
                                FlashLevel::Info,
                            );
                        }
                    }
                }
            }
            Action::DeleteSentence => {
                if let Some(sid) = self.selected_sentence_id() {
                    self.confirm_state = Some(ConfirmDialog {
                        message: format!(
                            "Delete sentence \"{}\"?",
                            sid.chars().take(20).collect::<String>()
                        ),
                        action: ConfirmAction::DeleteSentence { sentence_id: sid },
                    });
                }
            }
            Action::MoveSentenceUp => {
                if let Some(idx) = self.selected_sentence_idx() {
                    if idx > 0 {
                        let sid = self.project.sentences[idx].id.clone();
                        self.cancel_sentence_pipeline(&sid);
                        self.project.sentences.swap(idx, idx - 1);
                        self.sentence_list_state.select(Some(idx - 1));
                        self.dirty = true;
                    }
                }
            }
            Action::MoveSentenceDown => {
                if let Some(idx) = self.selected_sentence_idx() {
                    if idx + 1 < self.project.sentences.len() {
                        let sid = self.project.sentences[idx].id.clone();
                        self.cancel_sentence_pipeline(&sid);
                        self.project.sentences.swap(idx, idx + 1);
                        self.sentence_list_state.select(Some(idx + 1));
                        self.dirty = true;
                    }
                }
            }
            Action::SelectSentence => {
                self.focus = Focus::Attempt;
                self.candidate_list_state.select(Some(0));
            }
            Action::RunPipeline => {
                if let Some(sid) = self.selected_sentence_id() {
                    self.run_pipeline(sid);
                }
            }
            Action::RunAllPipeline => {
                let ids: Vec<String> = self
                    .project
                    .sentences
                    .iter()
                    .map(|s| s.id.clone())
                    .collect();
                for id in ids {
                    self.run_pipeline(id);
                }
            }
            Action::OpenSources => {
                self.source_list_state.select(Some(0));
                self.modal = Some(Modal::Sources);
            }
            Action::OpenSpeakers => {
                self.speaker_list_state.select(Some(0));
                self.modal = Some(Modal::Speakers);
            }
            Action::OpenParams => self.modal = Some(Modal::Params),
            Action::OpenExport => self.modal = Some(Modal::Export),
            Action::OpenProject => {
                let default = self
                    .data_dir
                    .join(DEFAULT_PROJECT_FILENAME)
                    .to_string_lossy()
                    .to_string();
                self.input_state = InputState {
                    active: true,
                    prompt: "Project file path:".to_string(),
                    buffer: default.clone(),
                    cursor: 0,
                    action: InputAction::ProjectName,
                };
            }
            Action::NewProject => {
                if self.dirty {
                    self.confirm_state = Some(ConfirmDialog {
                        message: "Unsaved changes. Create new project?".to_string(),
                        action: ConfirmAction::NewProject,
                    });
                } else {
                    self.project = Project::new(String::new());
                    self.project_path = None;
                    self.dirty = false;
                    self.sync_list_states();
                }
            }
            Action::PreviewOutput => {
                if let Err(e) = self.preview_output() {
                    self.flash(&format!("Preview failed: {}", e), FlashLevel::Error);
                }
            }
            Action::ChangeTargetSpeaker => {
                let speakers: Vec<String> =
                    self.project.speakers.iter().map(|s| s.label.clone()).collect();
                if let Some(sentence) = self.selected_sentence_mut() {
                    if !speakers.is_empty() {
                        let next = if let Some(ref current) = sentence.target_speaker_label {
                            let pos = speakers
                                .iter()
                                .position(|l| l == current)
                                .unwrap_or(0);
                            (pos + 1) % speakers.len()
                        } else {
                            0
                        };
                        sentence.target_speaker_label = Some(speakers[next].clone());
                        self.dirty = true;
                        self.flash(
                            &format!("Target speaker: {}", speakers[next]),
                            FlashLevel::Info,
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn dispatch_attempt(&mut self, action: Action) {
        match &action {
            Action::Up => {
                let n = self
                    .selected_attempt()
                    .map(|a| a.candidates.len())
                    .unwrap_or(0);
                if n > 0 {
                    let sel = self
                        .candidate_list_state
                        .selected()
                        .map(|s| s.saturating_sub(1))
                        .unwrap_or(0);
                    self.candidate_list_state.select(Some(sel));
                }
            }
            Action::Down => {
                let n = self
                    .selected_attempt()
                    .map(|a| a.candidates.len())
                    .unwrap_or(0);
                if n > 0 {
                    let sel = self
                        .candidate_list_state
                        .selected()
                        .map(|s| (s + 1).min(n - 1))
                        .unwrap_or(0);
                    self.candidate_list_state.select(Some(sel));
                }
            }
            Action::Tab | Action::ShiftTab => self.focus = Focus::Sentences,
            Action::NewAttempt => {
                if let Some(sid) = self.selected_sentence_id() {
                    self.run_pipeline(sid);
                }
                self.candidate_list_state.select(Some(0));
            }
            Action::NextAttempt => {
                let slen = self
                    .selected_sentence()
                    .map(|s| s.attempts.len())
                    .unwrap_or(0);
                if slen == 0 {
                    return;
                }
                if let Some(sentence) = self.selected_sentence_mut() {
                    let current = sentence.selected_attempt_idx.unwrap_or(0);
                    sentence.selected_attempt_idx = Some((current + 1).min(slen - 1));
                    self.dirty = true;
                }
                self.candidate_list_state.select(Some(0));
            }
            Action::PrevAttempt => {
                if let Some(sentence) = self.selected_sentence_mut() {
                    let current = sentence.selected_attempt_idx.unwrap_or(0);
                    if current > 0 {
                        sentence.selected_attempt_idx = Some(current - 1);
                        self.dirty = true;
                    }
                }
                self.candidate_list_state.select(Some(0));
            }
            Action::SelectAttempt => {
                let _sid = self.selected_sentence_id();
                if let Some(sentence) = self.selected_sentence_mut() {
                    if let Some(attempt) = sentence.selected_attempt_mut() {
                        attempt.selected = true;
                    }
                    if sentence.selected_attempt_idx.is_none() {
                        let idx = sentence.attempts.iter().position(|a| a.selected);
                        sentence.selected_attempt_idx = idx;
                    }
                }
                self.dirty = true;
            }
            Action::DeleteAttempt => {
                let info = self
                    .selected_sentence()
                    .and_then(|s| s.selected_attempt().map(|a| (s.id.clone(), a.id.clone())));
                if let Some((sid, aid)) = info {
                    self.confirm_state = Some(ConfirmDialog {
                        message: format!("Delete attempt {}?", &aid[..8.min(aid.len())]),
                        action: ConfirmAction::DeleteAttempt {
                            sentence_id: sid,
                            attempt_id: aid,
                        },
                    });
                }
            }
            Action::UseCandidate(idx) => {
                let sid = match self.selected_sentence_id() {
                    Some(id) => id,
                    None => return,
                };

                // Gather info outside mutable borrow
                let candidate_idx = *idx;
                let next;

                {
                    let sentence = match self.project.sentence_mut(&sid) {
                        Some(s) => s,
                        None => return,
                    };
                    let attempt = match sentence.selected_attempt_mut() {
                        Some(a) => a,
                        None => return,
                    };

                    if candidate_idx >= attempt.candidates.len() {
                        return;
                    }

                    attempt.candidate_index = candidate_idx;
                    attempt.status.match_ = StepStatus::NotStarted;
                    attempt.status.render = StepStatus::NotStarted;

                    let tts_path = attempt
                        .candidates
                        .get(candidate_idx)
                        .map(|c| c.path.clone())
                        .unwrap_or(attempt.tts_wav.clone());
                    attempt.tts_wav = tts_path.clone();

                    next = (
                        attempt.id.clone(),
                        tts_path,
                        attempt.plan_path.clone(),
                        attempt.lambda_dur,
                        attempt.lambda_cut,
                        attempt.lambda_contiguity,
                        sentence.text.clone(),
                        sentence.speaker_label.clone(),
                        sentence.target_speaker_label.clone(),
                    );
                    self.dirty = true;
                }

                let (
                    aid,
                    tts_wav,
                    plan_path,
                    lambda_dur,
                    lambda_cut,
                    lambda_contiguity,
                    text,
                    speaker_label,
                    target_label,
                ) = next;

                self.send_match_step(
                    &sid,
                    &aid,
                    &tts_wav,
                    &plan_path,
                    &text,
                    &speaker_label,
                    target_label.as_deref(),
                    lambda_dur,
                    lambda_cut,
                    lambda_contiguity,
                );
            }
            Action::PreviewOutput => {
                let candidate_info = self
                    .candidate_list_state
                    .selected()
                    .and_then(|sel| {
                        self.selected_attempt()
                            .and_then(|a| a.candidates.get(sel))
                            .map(|c| (sel, c.path.clone()))
                    });

                if let Some((sel, path)) = candidate_info {
                    if path.is_empty() || !Path::new(&path).exists() {
                        self.flash(
                            &format!("Candidate {} file not found", sel + 1),
                            FlashLevel::Error,
                        );
                    } else {
                        match MpvHandle::play(Path::new(&path)) {
                            Ok(handle) => {
                                self.mpv = Some(handle);
                                self.previewing_span = None;
                                self.playing_label =
                                    Some(format!("Playing candidate {}", sel + 1));
                                self.flash(
                                    &format!("Playing candidate {}", sel + 1),
                                    FlashLevel::Info,
                                );
                            }
                            Err(e) => self.flash(
                                &format!("Preview failed: {}", e),
                                FlashLevel::Error,
                            ),
                        }
                    }
                } else if let Err(e) = self.preview_output() {
                    self.flash(&format!("Preview failed: {}", e), FlashLevel::Error);
                }
            }
            Action::PreviewSpan(i) => {
                if let Err(e) = self.preview_span(*i) {
                    self.flash(&format!("Preview failed: {}", e), FlashLevel::Info);
                }
            }
            Action::EditSentence => {
                if let Some(sentence) = self.selected_sentence() {
                    let text = sentence.text.clone();
                    let id = sentence.id.clone();
                    self.input_state = InputState {
                        active: true,
                        prompt: "Edit sentence:".to_string(),
                        buffer: text.clone(),
                        cursor: text.len(),
                        action: InputAction::EditSentence { sentence_id: id },
                    };
                }
            }
            Action::OpenSources => {
                self.source_list_state.select(Some(0));
                self.modal = Some(Modal::Sources);
            }
            Action::OpenSpeakers => {
                self.speaker_list_state.select(Some(0));
                self.modal = Some(Modal::Speakers);
            }
            Action::OpenParams => self.modal = Some(Modal::Params),
            Action::OpenExport => self.modal = Some(Modal::Export),
            Action::OpenProject => {
                let default = self
                    .data_dir
                    .join(DEFAULT_PROJECT_FILENAME)
                    .to_string_lossy()
                    .to_string();
                self.input_state = InputState {
                    active: true,
                    prompt: "Project file path:".to_string(),
                    buffer: default.clone(),
                    cursor: 0,
                    action: InputAction::ProjectName,
                };
            }
            Action::NewProject => {
                if self.dirty {
                    self.confirm_state = Some(ConfirmDialog {
                        message: "Unsaved changes. Create new project?".to_string(),
                        action: ConfirmAction::NewProject,
                    });
                } else {
                    self.project = Project::new(String::new());
                    self.project_path = None;
                    self.dirty = false;
                    self.sync_list_states();
                }
            }
            Action::RunPipeline => {
                if let Some(sid) = self.selected_sentence_id() {
                    self.run_pipeline(sid);
                }
            }
            Action::ChangeTargetSpeaker => {
                let speakers: Vec<String> =
                    self.project.speakers.iter().map(|s| s.label.clone()).collect();
                if let Some(sentence) = self.selected_sentence_mut() {
                    if !speakers.is_empty() {
                        let next = if let Some(ref current) = sentence.target_speaker_label {
                            let pos = speakers
                                .iter()
                                .position(|l| l == current)
                                .unwrap_or(0);
                            (pos + 1) % speakers.len()
                        } else {
                            0
                        };
                        sentence.target_speaker_label = Some(speakers[next].clone());
                        self.dirty = true;
                        self.flash(
                            &format!("Target speaker: {}", speakers[next]),
                            FlashLevel::Info,
                        );
                    }
                }
            }
            Action::RerunSynth => {
                if let Some(sid) = self.selected_sentence_id() {
                    self.run_pipeline(sid);
                }
            }
            Action::Rematch => {
                let (sid, aid, tts_wav, plan_path, text, speaker_label, target_label, ld, lc, lg) =
                    {
                        let sentence = match self.selected_sentence() {
                            Some(s) => s,
                            None => return,
                        };
                        let attempt = match sentence.selected_attempt() {
                            Some(a) => a,
                            None => return,
                        };
                        if attempt.tts_wav.is_empty() {
                            self.flash("No TTS file for rematch", FlashLevel::Error);
                            return;
                        }
                        (
                            sentence.id.clone(),
                            attempt.id.clone(),
                            attempt.tts_wav.clone(),
                            attempt.plan_path.clone(),
                            sentence.text.clone(),
                            sentence.speaker_label.clone(),
                            sentence.target_speaker_label.clone(),
                            attempt.lambda_dur,
                            attempt.lambda_cut,
                            attempt.lambda_contiguity,
                        )
                    };
                if let Some(sentence) = self.project.sentence_mut(&sid) {
                    if let Some(attempt) = sentence.attempts.iter_mut().find(|a| a.id == aid) {
                        attempt.status.match_ = StepStatus::Running;
                        attempt.status.render = StepStatus::NotStarted;
                    }
                }
                self.send_match_step(
                    &sid, &aid, &tts_wav, &plan_path, &text, &speaker_label,
                    target_label.as_deref(), ld, lc, lg,
                );
            }
            Action::Rerender => {
                let (sid, aid, plan_path, output_wav) = {
                    let sentence = match self.selected_sentence() {
                        Some(s) => s,
                        None => return,
                    };
                    let attempt = match sentence.selected_attempt() {
                        Some(a) => a,
                        None => return,
                    };
                    if attempt.plan_path.is_empty() {
                        self.flash("No plan file for rerender", FlashLevel::Error);
                        return;
                    }
                    (
                        sentence.id.clone(),
                        attempt.id.clone(),
                        attempt.plan_path.clone(),
                        attempt.output_wav.clone(),
                    )
                };
                self.send_render_step(&sid, &aid, &plan_path, &output_wav);
            }
            _ => {}
        }
    }
}
