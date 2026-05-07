use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, Paragraph, Widget};

use crate::app::App;
use crate::project::StepStatus;
use crate::ui::{theme, timeline};

pub fn render(area: Rect, buf: &mut Buffer, app: &App) {
    let block = Block::bordered()
        .border_style(theme::border_style())
        .title(" Attempt ");
    let inner = block.inner(area);
    block.render(area, buf);

    let sentence = match app.selected_sentence() {
        Some(s) => s,
        None => {
            let p = Paragraph::new("No sentence selected").style(theme::dim_style());
            p.render(inner, buf);
            return;
        }
    };

    let chunks = Layout::vertical([
        Constraint::Length(2), // sentence info
        Constraint::Length(1), // step status bar
        Constraint::Length(1), // attempt nav
        Constraint::Fill(1),   // main content
    ])
    .split(inner);

    // Row 0: sentence text + speaker
    let text_line = Line::from(vec![
        Span::styled("Text: ", theme::accent_style()),
        Span::raw(&sentence.text),
    ]);
    let speaker_text = if let Some(ref tgt) = sentence.target_speaker_label {
        format!("Speaker: {} → {}", sentence.speaker_label, tgt)
    } else {
        format!("Speaker: {}", sentence.speaker_label)
    };
    let speaker_line = Line::from(vec![
        Span::styled("", theme::dim_style()),
        Span::raw(speaker_text),
    ]);

    Paragraph::new(vec![text_line, speaker_line]).render(chunks[0], buf);

    // Row 1: step status bar
    let attempt = match sentence.selected_attempt() {
        Some(a) => a,
        None => {
            let p = Paragraph::new("No attempts — press [r] to run").style(theme::dim_style());
            p.render(chunks[1], buf);

            render_empty_attempt(chunks[2], chunks[3], buf, area);
            return;
        }
    };

    render_step_status(chunks[1], buf, attempt);

    // Row 2: attempt navigation
    let nav_line = if sentence.attempts.len() > 1 {
        let idx = sentence.selected_attempt_idx.map(|i| i + 1).unwrap_or(1);
        Line::from(vec![
            Span::styled(
                format!("Attempt {}/{}  ", idx, sentence.attempts.len()),
                theme::accent_style(),
            ),
            Span::styled(
                "[←/→] prev/next  [n] new  [s] select  [x] delete",
                theme::dim_style(),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled("Attempt 1/1  ", theme::accent_style()),
            Span::styled("[n] new  [s] select  [x] delete", theme::dim_style()),
        ])
    };
    Paragraph::new(nav_line).render(chunks[2], buf);

    // Row 3+: main content (candidates + metrics + timeline)
    render_attempt_detail(chunks[3], buf, app);
}

fn render_step_status(area: Rect, buf: &mut Buffer, attempt: &crate::project::Attempt) {
    let synth_icon = match attempt.status.synth {
        StepStatus::NotStarted => "·",
        StepStatus::Running => "~",
        StepStatus::Done => "✓",
        StepStatus::Error => "!",
    };
    let match_icon = match attempt.status.match_ {
        StepStatus::NotStarted => "·",
        StepStatus::Running => "~",
        StepStatus::Done => "✓",
        StepStatus::Error => "!",
    };
    let render_icon = match attempt.status.render {
        StepStatus::NotStarted => "·",
        StepStatus::Running => "~",
        StepStatus::Done => "✓",
        StepStatus::Error => "!",
    };

    let line = Line::from(vec![
        Span::styled(
            format!(" synth:{synth_icon} "),
            if attempt.status.synth == StepStatus::Error {
                theme::error_style()
            } else {
                theme::default_style()
            },
        ),
        Span::styled("│", theme::dim_style()),
        Span::styled(
            format!(" match:{match_icon} "),
            if attempt.status.match_ == StepStatus::Error {
                theme::error_style()
            } else {
                theme::default_style()
            },
        ),
        Span::styled("│", theme::dim_style()),
        Span::styled(
            format!(" render:{render_icon} "),
            if attempt.status.render == StepStatus::Error {
                theme::error_style()
            } else {
                theme::default_style()
            },
        ),
    ]);

    Paragraph::new(line).render(area, buf);

    if let Some(ref err) = attempt.error {
        let err_area = Rect::new(area.x, area.y + 1, area.width, 1);
        let err_line = Line::from(vec![
            Span::styled("Error: ", theme::error_style()),
            Span::styled(&err.message, theme::red_style()),
        ]);
        Paragraph::new(err_line).render(err_area, buf);
    }
}

fn render_attempt_detail(area: Rect, buf: &mut Buffer, app: &App) {
    let attempt = match app.selected_attempt() {
        Some(a) => a,
        None => return,
    };

    // Split: candidates | timeline
    let has_candidates = app
        .selected_attempt()
        .map(|a| !a.candidates.is_empty())
        .unwrap_or(false);
    let has_timeline = attempt.status.render == StepStatus::Done;

    let chunks = if has_candidates && has_timeline {
        let mid = area.width / 2;
        Layout::horizontal([
            Constraint::Length(mid),
            Constraint::Length(area.width.saturating_sub(mid)),
        ])
        .split(area)
    } else if has_candidates {
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(0)]).split(area)
    } else {
        Layout::horizontal([Constraint::Length(0), Constraint::Fill(1)]).split(area)
    };

    if has_candidates {
        let left = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1), // metrics
        ])
        .split(chunks[0]);

        render_candidates(left[0], buf, app);
        render_metrics(left[1], buf, app);
    } else if !has_timeline {
        let p = Paragraph::new("Press [r] to run pipeline")
            .style(theme::dim_style())
            .centered();
        p.render(area, buf);
        return;
    }

    if has_timeline {
        timeline::render(chunks[1], buf, app);
    }
}

fn render_candidates(area: Rect, buf: &mut Buffer, app: &App) {
    let attempt = match app.selected_attempt() {
        Some(a) => a,
        None => return,
    };

    let items: Vec<ListItem> = attempt
        .candidates
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let is_selected = i == attempt.candidate_index;
            let marker = if is_selected { "*" } else { " " };
            let text = format!(
                "{} [{}] CER={:.3} dur={:.1}s",
                marker,
                i + 1,
                c.cer,
                c.duration_s,
            );
            if is_selected {
                ListItem::new(Line::from(Span::styled(text, theme::accent_style())))
            } else {
                ListItem::new(text)
            }
        })
        .collect();

    let list = List::new(items)
        .block(Block::bordered().title(" Candidates "))
        .highlight_style(theme::selected_style());

    ratatui::widgets::StatefulWidget::render(
        list,
        area,
        buf,
        &mut app.candidate_list_state.clone(),
    );
}

fn render_metrics(area: Rect, buf: &mut Buffer, app: &App) {
    let attempt = match app.selected_attempt() {
        Some(a) => a,
        None => return,
    };

    let m = match &attempt.metrics {
        Some(m) => m,
        None => {
            let p = Paragraph::new("No metrics yet").style(theme::dim_style());
            p.render(area, buf);
            return;
        }
    };

    let text = format!(
        "spans:{} cov:{:.3} wer:{:.3} sil:{:.3} disc:{:.3} spk:{:.3} dur:{:.1}s",
        m.n_spans, m.coverage, m.wer, m.silence_ratio, m.boundary_disc, m.speaker_cos, m.out_dur_s,
    );

    let line = Line::from(Span::styled(text, theme::dim_style()));
    Paragraph::new(line).render(area, buf);
}

fn render_empty_attempt(_rect1: Rect, _rect2: Rect, _buf: &mut Buffer, _full_area: Rect) {
    // Empty placeholder — handled by the caller
}
