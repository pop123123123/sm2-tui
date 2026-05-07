pub mod attempt;
pub mod confirm;
pub mod flash;
pub mod input;
pub mod keyhint;
pub mod modals;
pub mod progress;
pub mod sentences;
pub mod status;
pub mod theme;
pub mod timeline;
pub mod widgets;

use crate::app::App;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::Frame;

/// Root render function called from main loop.
pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let buf = frame.buffer_mut();

    // Vertical layout: status bar | main | keyhint | [progress]
    let has_progress = app.progress.is_some();
    let mut constraints = vec![
        Constraint::Length(1), // status
        Constraint::Fill(1),   // main content
        Constraint::Length(1), // keyhint
    ];
    if has_progress {
        constraints.push(Constraint::Length(1)); // progress
    }

    let layout = Layout::vertical(constraints).split(area);

    // Status bar
    status::render(
        layout[0],
        buf,
        &app.project.name,
        app.project.sources.len(),
        app.project.speakers.len(),
        app.project.sentences.len(),
        app.project.global_params.lambda_dur,
        app.project.global_params.lambda_cut,
        app.project.global_params.lambda_contiguity,
    );

    // Main content: horizontal split 30/70
    let main = Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(layout[1]);

    // Left: sentence list
    let left_area = main[0];
    sentences::render(left_area, buf, app);

    // Right: attempt details
    let right_area = main[1];
    attempt::render(right_area, buf, app);

    // Progress bar
    if let Some(ref progress) = app.progress {
        let progress_area = layout[3];
        progress::render(
            progress_area,
            buf,
            &progress.step,
            progress.percent,
            &progress.label,
        );
    }

    // Keybinding bar
    keyhint::render(layout[2], buf, app.playing_label.as_deref());

    // Modal overlay
    if let Some(ref modal) = app.modal {
        modals::render(area, buf, modal, app);
    }

    // Confirm dialog
    if let Some(ref confirm) = app.confirm_state {
        confirm::render(area, buf, &confirm.message);
    }

    // Text input
    if app.input_state.active {
        input::render(area, buf, &app.input_state);
    }

    // Flash notification
    if let Some(ref flash) = app.flash {
        flash::render(layout[1], buf, &flash.text, &flash.level);
    }
}

/// Helper to create a centered rectangle.
pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let width = (area.width * percent_x / 100).min(area.width);
    let height = (area.height * percent_y / 100).min(area.height);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width, height)
}
