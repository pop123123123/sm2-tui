use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend_path: Option<String>,
    #[serde(default)]
    pub global_params: GlobalParams,
    #[serde(default)]
    pub sources: Vec<ProjectSource>,
    #[serde(default)]
    pub speakers: Vec<ProjectSpeaker>,
    #[serde(default)]
    pub sentences: Vec<Sentence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalParams {
    #[serde(default = "default_lambda_dur")]
    pub lambda_dur: f64,
    #[serde(default = "default_lambda_cut")]
    pub lambda_cut: f64,
    #[serde(default = "default_lambda_contiguity")]
    pub lambda_contiguity: f64,
    #[serde(default = "default_n_candidates")]
    pub n_candidates: u32,
    #[serde(default = "default_keep_candidates")]
    pub keep_candidates: u32,
    #[serde(default = "default_crossfade_ms")]
    pub crossfade_ms: u32,
}

fn default_lambda_dur() -> f64 {
    0.10
}
fn default_lambda_cut() -> f64 {
    0.02
}
fn default_lambda_contiguity() -> f64 {
    0.01
}
fn default_n_candidates() -> u32 {
    5
}
fn default_keep_candidates() -> u32 {
    5
}
fn default_crossfade_ms() -> u32 {
    7
}

impl Default for GlobalParams {
    fn default() -> Self {
        Self {
            lambda_dur: 0.10,
            lambda_cut: 0.02,
            lambda_contiguity: 0.01,
            n_candidates: 5,
            keep_candidates: 5,
            crossfade_ms: 7,
        }
    }
}

impl GlobalParams {
    pub fn defaults() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSource {
    pub source_id: i64,
    pub label: String,
    pub speaker_id: i64,
    pub path: String,
    pub original_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_path: Option<String>,
    pub duration_ms: i64,
    #[serde(default)]
    pub indexed: bool,
    #[serde(default)]
    pub diarized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSpeaker {
    pub speaker_id: i64,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_wav_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sentence {
    pub id: String,
    pub text: String,
    pub speaker_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_speaker_label: Option<String>,
    #[serde(default)]
    pub attempts: Vec<Attempt>,
    #[serde(default)]
    pub selected_attempt_idx: Option<usize>,
    #[serde(default)]
    pub export_selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attempt {
    pub id: String,
    pub tts_wav: String,
    pub candidate_index: usize,
    pub plan_path: String,
    pub output_wav: String,
    #[serde(default = "default_lambda_dur")]
    pub lambda_dur: f64,
    #[serde(default = "default_lambda_cut")]
    pub lambda_cut: f64,
    #[serde(default = "default_lambda_contiguity")]
    pub lambda_contiguity: f64,
    #[serde(default = "default_n_candidates")]
    pub n_candidates: u32,
    #[serde(default = "default_keep_candidates")]
    pub keep_candidates: u32,
    #[serde(default)]
    pub candidates: Vec<CandidateInfo>,
    #[serde(default)]
    pub status: AttemptStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<BackendError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metrics: Option<Metrics>,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AttemptStatus {
    #[serde(default)]
    pub synth: StepStatus,
    #[serde(default)]
    pub match_: StepStatus,
    #[serde(default)]
    pub render: StepStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum StepStatus {
    #[default]
    NotStarted,
    Running,
    Done,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateInfo {
    pub index: usize,
    pub path: String,
    pub cer: f64,
    pub duration_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metrics {
    pub coverage: f64,
    pub silence_ratio: f64,
    pub wer: f64,
    pub speaker_cos: f64,
    pub tts_cos: f64,
    pub boundary_disc: f64,
    pub n_spans: u32,
    pub out_dur_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentenceStatus {
    NotStarted,
    InProgress,
    Done,
    Error,
}

impl Project {
    pub fn new(name: String) -> Self {
        Self {
            version: 1,
            name,
            backend_path: None,
            global_params: GlobalParams::default(),
            sources: Vec::new(),
            speakers: Vec::new(),
            sentences: Vec::new(),
        }
    }

    pub fn load(path: &std::path::Path) -> anyhow::Result<Self> {
        let data = std::fs::read_to_string(path)?;
        let project: Self = serde_json::from_str(&data)?;
        Ok(project)
    }

    pub fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let data = serde_json::to_string_pretty(self)?;
        std::fs::write(path, data)?;
        Ok(())
    }

    pub fn sentence(&self, id: &str) -> Option<&Sentence> {
        self.sentences.iter().find(|s| s.id == id)
    }

    pub fn sentence_mut(&mut self, id: &str) -> Option<&mut Sentence> {
        self.sentences.iter_mut().find(|s| s.id == id)
    }

    pub fn next_source_id(&self) -> i64 {
        self.sources
            .iter()
            .map(|s| s.source_id)
            .max()
            .map_or(1, |max| max + 1)
    }

    pub fn next_speaker_id(&self) -> i64 {
        self.speakers
            .iter()
            .map(|s| s.speaker_id)
            .max()
            .map_or(1, |max| max + 1)
    }

    pub fn generate_sentence_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    pub fn generate_attempt_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    pub fn data_dir(&self, project_dir: &std::path::Path) -> PathBuf {
        project_dir.join("data")
    }

    pub fn cache_path(&self, project_dir: &std::path::Path, filename: &str) -> PathBuf {
        project_dir.join("data").join("cache").join(filename)
    }
}

impl Sentence {
    pub fn new(text: String, speaker_label: String) -> Self {
        Self {
            id: Project::generate_sentence_id(),
            text,
            speaker_label,
            target_speaker_label: None,
            attempts: Vec::new(),
            selected_attempt_idx: None,
            export_selected: false,
        }
    }

    pub fn selected_attempt(&self) -> Option<&Attempt> {
        match self.selected_attempt_idx {
            Some(idx) => self.attempts.get(idx),
            None => self.attempts.iter().find(|a| a.selected),
        }
    }

    pub fn selected_attempt_mut(&mut self) -> Option<&mut Attempt> {
        if let Some(idx) = self.selected_attempt_idx {
            return self.attempts.get_mut(idx);
        }
        self.attempts.iter_mut().find(|a| a.selected)
    }

    pub fn attempt(&self, id: &str) -> Option<&Attempt> {
        self.attempts.iter().find(|a| a.id == id)
    }

    pub fn status_summary(&self) -> SentenceStatus {
        let selected = match self.selected_attempt() {
            Some(a) => a,
            None => {
                if self.attempts.is_empty() {
                    return SentenceStatus::NotStarted;
                }
                self.attempts.last().unwrap()
            }
        };

        let any_running = selected.status.synth == StepStatus::Running
            || selected.status.match_ == StepStatus::Running
            || selected.status.render == StepStatus::Running;
        if any_running {
            return SentenceStatus::InProgress;
        }

        let any_error = selected.status.synth == StepStatus::Error
            || selected.status.match_ == StepStatus::Error
            || selected.status.render == StepStatus::Error
            || selected.error.is_some();
        if any_error {
            return SentenceStatus::Error;
        }

        let all_done = selected.status.synth == StepStatus::Done
            && selected.status.match_ == StepStatus::Done
            && selected.status.render == StepStatus::Done;
        if all_done {
            return SentenceStatus::Done;
        }

        SentenceStatus::NotStarted
    }
}
