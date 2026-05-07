mod common;

use sm_tui::action::Action;
use sm_tui::app::App;
use sm_tui::backend::Backend;
use sm_tui::config::Config;
use sm_tui::project::{SentenceStatus, StepStatus};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn backend_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SM_BACKEND_PATH") {
        if !path.is_empty() {
            let p = Path::new(&path);
            if p.join("pyproject.toml").exists() {
                return Some(p.to_path_buf());
            }
        }
    }
    let candidates = [
        "/home/louis/projets/sm2/project",
        "../project",
        ".",
    ];
    for c in &candidates {
        let p = Path::new(c);
        if p.join("pyproject.toml").exists() {
            return Some(p.to_path_buf());
        }
    }
    None
}

fn wait_for_backend(app: &mut App, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        while let Some(ev) = app.backend.try_recv() {
            app.handle_backend_event(ev);
        }
        if app.active_tasks.is_empty() && app.progress.is_none() {
            return true;
        }
        if start.elapsed() > timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn assert_wait(app: &mut App, timeout: Duration, label: &str) {
    let ok = wait_for_backend(app, timeout);
    assert!(
        ok,
        "{} timed out after {:?}. active_tasks: {}, progress: {:?}",
        label,
        timeout,
        app.active_tasks.len(),
        app.progress,
    );
}

#[test]
fn test_e2e_scenario() {
    let bp = match backend_path() {
        Some(p) => p,
        None => {
            eprintln!("Skipping: backend not found");
            return;
        }
    };

    let temp = std::env::temp_dir().join("sm-tui-e2e-scenario");
    let _ = std::fs::create_dir_all(&temp);
    let data_dir = temp.join("sm_data");

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let (backend, cmd_tx) = Backend::new(bp.clone(), data_dir.clone());
        let config = Config {
            backend_path: bp,
            projects_dir: data_dir.clone(),
        };
        let mut app = App::new_test(config, backend, cmd_tx);

        // -----------------------------------------------------------------------
        // 1. Add speaker
        // -----------------------------------------------------------------------
        app.dispatch(Action::OpenSpeakers);
        app.dispatch(Action::AddSpeaker);
        app.input_state.buffer = "test_spk".to_string();
        app.input_state.cursor = 8;
        app.dispatch(Action::Confirm);
        assert_eq!(app.project.speakers.len(), 1);
        assert_eq!(app.project.speakers[0].label, "test_spk");
        app.dispatch(Action::Back);

        // -----------------------------------------------------------------------
        // 2. Add source from YouTube URL (yt-ingest)
        // -----------------------------------------------------------------------
        app.dispatch(Action::OpenSources);
        app.dispatch(Action::AddSourceUrl);
        app.input_state.buffer = "https://youtu.be/fslUZZ_i4DU".to_string();
        app.input_state.cursor = app.input_state.buffer.len();
        assert!(app.input_state.active, "input should be active");
        assert!(
            matches!(&app.input_state.action, sm_tui::app::InputAction::UrlIngest { .. }),
            "should be UrlIngest action"
        );
        app.dispatch(Action::Confirm);
        assert!(
            !app.active_tasks.is_empty(),
            "yt-ingest task should be queued. input_active: {}",
            app.input_state.active,
        );
        eprintln!("  yt-ingest task queued");
        assert_wait(&mut app, Duration::from_secs(120), "yt-ingest");
        assert!(!app.project.sources.is_empty(), "source not added by yt-ingest");
        let source_id = app.project.sources[0].source_id;
        eprintln!("  source_id={}", source_id);
        assert!(
            !app.project.speakers.is_empty(),
            "speakers should be synced from DB after yt-ingest"
        );
        eprintln!(
            "  speakers synced: {}",
            app.project.speakers.len()
        );

        // -----------------------------------------------------------------------
        // 3. Index source
        // -----------------------------------------------------------------------
        app.source_list_state.select(Some(0));
        app.dispatch(Action::IndexSource);
        assert_wait(&mut app, Duration::from_secs(300), "index");
        assert!(
            app.project.sources[0].indexed,
            "source should be indexed"
        );

        // -----------------------------------------------------------------------
        // 4. Clone speaker
        // -----------------------------------------------------------------------
        app.dispatch(Action::Back);
        app.dispatch(Action::OpenSpeakers);
        app.speaker_list_state.select(Some(0));
        app.dispatch(Action::CloneSpeaker);
        assert_wait(&mut app, Duration::from_secs(60), "clone");

        if app.project.speakers[0].ref_wav_path.is_none() {
            eprintln!("  auto-select failed, cloning with explicit --ref");
            let source_path = app.project.sources[0].path.clone();
            let task_id = app.alloc_task_id();
            app.active_tasks.insert(
                task_id,
                sm_tui::app::ActiveTask {
                    sentence_id: None,
                    attempt_id: None,
                    step: "clone".to_string(),
                },
            );
            let _ = app.backend_cmd_tx.send(sm_tui::backend::BackendCmd::RunClone {
                task_id,
                speaker_label: "test_spk".to_string(),
                ref_wav: Some(source_path),
            });
            assert_wait(&mut app, Duration::from_secs(60), "clone (--ref)");
        }

        assert!(
            app.project.speakers[0].ref_wav_path.is_some(),
            "speaker should have ref_wav_path after clone"
        );
        eprintln!(
            "  clone done, ref_wav={:?}, speakers in list: {}",
            app.project.speakers[0].ref_wav_path,
            app.project.speakers.len(),
        );

        // -----------------------------------------------------------------------
        // 5. Add a sentence
        // -----------------------------------------------------------------------
        app.modal = None;
        app.dispatch(Action::AddSentence);
        app.input_state.buffer = "hello world test".to_string();
        app.input_state.cursor = app.input_state.buffer.len();
        app.dispatch(Action::Confirm);
        assert_eq!(app.project.sentences.len(), 1);
        assert_eq!(app.project.sentences[0].text, "hello world test");
        let sid = app.project.sentences[0].id.clone();

        // -----------------------------------------------------------------------
        // 6. Run pipeline (synth → match → render cascade)
        // -----------------------------------------------------------------------
        app.dispatch(Action::RunPipeline);
        assert_wait(&mut app, Duration::from_secs(300), "full pipeline");

        let sentence = app.project.sentence(&sid).unwrap();
        let attempt = sentence.selected_attempt().expect("no attempt selected");

        assert_eq!(
            attempt.status.synth,
            StepStatus::Done,
            "synth should be Done"
        );
        assert!(
            !attempt.candidates.is_empty(),
            "should have TTS candidates"
        );
        assert!(
            attempt.candidates[0].cer >= 0.0,
            "candidate should have cer"
        );
        eprintln!("  synth: {} candidates", attempt.candidates.len());

        assert_eq!(
            attempt.status.match_,
            StepStatus::Done,
            "match should be Done. error: {:?} flash: {:?}",
            attempt.error,
            app.flash,
        );
        assert!(!attempt.plan_path.is_empty(), "should have plan_path");
        eprintln!("  match: plan={}", attempt.plan_path);

        assert_eq!(
            attempt.status.render,
            StepStatus::Done,
            "render should be Done"
        );
        assert!(!attempt.output_wav.is_empty(), "should have output_wav");
        eprintln!("  render: output={}", attempt.output_wav);

        if let Some(ref m) = attempt.metrics {
            eprintln!(
                "  metrics: coverage={:.2} wer={:.2} n_spans={} dur={:.2}s",
                m.coverage, m.wer, m.n_spans, m.out_dur_s
            );
        }

        assert_eq!(
            sentence.status_summary(),
            SentenceStatus::Done,
            "sentence should be Done"
        );
        assert!(
            !app.project.speakers.is_empty(),
            "speakers should still be populated"
        );
        assert!(!sentence.speaker_label.is_empty(), "sentence should have a speaker");

        // -----------------------------------------------------------------------
        // 7. Verify output file exists
        // -----------------------------------------------------------------------
        let out_path = std::path::Path::new(&attempt.output_wav);
        assert!(out_path.exists(), "output wav not found: {}", attempt.output_wav);
        let meta = std::fs::metadata(out_path).unwrap();
        assert!(meta.len() > 0, "output wav is empty");

        eprintln!("  OK: e2e scenario complete, output={} ({} bytes)",
            attempt.output_wav, meta.len());

        // -----------------------------------------------------------------------
        // Cleanup
        // -----------------------------------------------------------------------
        let _ = std::fs::remove_dir_all(&temp);
    });
}
