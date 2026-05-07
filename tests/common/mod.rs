use sm_tui::app::{App, InputAction, InputState};
use sm_tui::backend::{Backend, BackendCmd, BackendEvent};
use sm_tui::config::Config;
use sm_tui::project::ProjectSpeaker;
use std::path::PathBuf;
use tokio::sync::mpsc;

pub struct TestApp {
    pub app: App,
    pub cmd_rx: mpsc::UnboundedReceiver<BackendCmd>,
    pub event_tx: mpsc::UnboundedSender<BackendEvent>,
}

impl TestApp {
    pub fn new() -> Self {
        let config = Config::resolve(Some("/tmp/sm-test-fake")).unwrap();
        let (backend, cmd_tx, cmd_rx, event_tx) = Backend::new_test();
        let app = App::new_test(config, backend, cmd_tx);

        TestApp {
            app,
            cmd_rx,
            event_tx,
        }
    }

    pub fn new_with_paths(backend_path: &str, data_dir: &str) -> Self {
        let config = Config::resolve(Some(backend_path)).unwrap();
        let cfg_override = Config {
            backend_path: PathBuf::from(backend_path),
            projects_dir: PathBuf::from(data_dir),
        };
        let (backend, cmd_tx, cmd_rx, event_tx) = Backend::new_test();
        let app = App::new_test(cfg_override, backend, cmd_tx);

        TestApp {
            app,
            cmd_rx,
            event_tx,
        }
    }

    pub fn with_speaker(mut self, label: &str) -> Self {
        self.app.project.speakers.push(ProjectSpeaker {
            speaker_id: 1,
            label: label.to_string(),
            ref_wav_path: Some("/fake/clone.wav".to_string()),
        });
        self
    }

    pub fn add_sentence_via_input(&mut self, text: &str) {
        self.app.input_state = InputState {
            active: true,
            prompt: "New sentence text:".to_string(),
            buffer: text.to_string(),
            cursor: text.len(),
            action: InputAction::AddSentence,
        };
        self.app.dispatch(sm_tui::action::Action::Confirm);
    }

    pub fn edit_sentence_via_input(&mut self, sentence_id: &str, new_text: &str) {
        self.app.input_state = InputState {
            active: true,
            prompt: "Edit sentence:".to_string(),
            buffer: new_text.to_string(),
            cursor: new_text.len(),
            action: InputAction::EditSentence {
                sentence_id: sentence_id.to_string(),
            },
        };
        self.app.dispatch(sm_tui::action::Action::Confirm);
    }

    pub fn confirm_dialog_accept(&mut self) {
        self.app.dispatch(sm_tui::action::Action::Confirm);
    }

    pub fn drain_cmds(&mut self) -> Vec<BackendCmd> {
        let mut cmds = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }

    pub fn inject_event(&mut self, event: BackendEvent) {
        let _ = self.event_tx.send(event);
        while let Some(ev) = self.app.backend.try_recv() {
            self.app.handle_backend_event(ev);
        }
    }

    pub fn sent_cmds_count(&mut self) -> usize {
        self.drain_cmds().len()
    }

    pub fn load_fixture(name: &str) -> serde_json::Value {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name);
        let data = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Failed to read fixture {}: {}", name, e));
        serde_json::from_str(&data)
            .unwrap_or_else(|e| panic!("Failed to parse fixture {}: {}", name, e))
    }
}

impl Default for TestApp {
    fn default() -> Self {
        Self::new()
    }
}

pub fn load_fixture(name: &str) -> serde_json::Value {
    TestApp::load_fixture(name)
}
