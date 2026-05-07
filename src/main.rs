mod action;
mod app;
mod backend;
mod config;
mod db;
mod player;
mod project;
mod ui;

use std::io::{self, stdout};
use std::time::Duration;

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use action::{key_to_action, Action};
use app::{App, FlashLevel};
use config::Config;
use ui::render;

fn main() -> Result<()> {
    let rt = tokio::runtime::Runtime::new()?;

    rt.block_on(async { run_app().await })
}

async fn run_app() -> Result<()> {
    let config = Config::resolve(None)?;
    let backend_path = config.backend_path.clone();
    let data_dir = config.projects_dir.clone();

    let mut app = App::new(config, backend_path, data_dir)?;

    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let result = run_event_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;

    if let Some(ref mut mpv) = app.mpv {
        let _ = mpv.stop();
    }

    result?;
    Ok(())
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    loop {
        // Drain keyboard events (non-blocking, short timeout)
        if event::poll(Duration::from_millis(8))? {
            if let Ok(event) = event::read() {
                match event {
                    Event::Key(key) => {
                        if key.kind != KeyEventKind::Press && key.kind != KeyEventKind::Repeat {
                            continue;
                        }

                        if app.input_state.active {
                            app.handle_input_key(key);
                            continue;
                        }

                        if app.confirm_state.is_some() {
                            match key.code {
                                KeyCode::Enter => app.dispatch(Action::Confirm),
                                KeyCode::Esc => app.dispatch(Action::Cancel),
                                _ => {}
                            }
                            continue;
                        }

                        let focus = app.focus;
                        let modal = app.modal;
                        let mpv_active = app.mpv.as_mut().map(|m| m.is_alive()).unwrap_or(false);

                        if let Some(action) =
                            key_to_action(key, focus, modal.as_ref(), false, mpv_active)
                        {
                            app.dispatch(action);
                        } else if let KeyCode::Char(c) = key.code {
                            app.flash(
                                &format!("? {} not bound", c),
                                FlashLevel::Info,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        // Drain all pending backend events
        while let Some(ev) = app.backend.try_recv() {
            app.handle_backend_event(ev);
        }

        // Check if mpv player finished
        let mpv_dead = app.mpv.as_mut().map(|m| !m.is_alive()).unwrap_or(false);
        if mpv_dead {
            app.mpv = None;
            app.previewing_span = None;
            app.playing_label = None;
        }

        // Draw the UI
        terminal.draw(|frame| {
            render(frame, app);
        })?;

        if app.should_quit {
            break;
        }
    }

    Ok(())
}
