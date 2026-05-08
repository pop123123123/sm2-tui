use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, Paragraph, Widget};

use crate::action::Modal;
use crate::app::App;
use crate::ui::theme;

pub fn render(area: Rect, buf: &mut Buffer, modal: &Modal, app: &App) {
    match modal {
        Modal::Help => render_help(area, buf),
        Modal::Sources => render_sources(area, buf, app),
        Modal::Speakers => render_speakers(area, buf, app),
        Modal::Params => render_params(area, buf, app),
        Modal::Export => render_export(area, buf, app),
    }
}

fn centered_box(area: Rect, buf: &mut Buffer, title: &str) -> Rect {
    let width = (area.width * 2 / 3).min(area.width).max(50);
    let height = (area.height * 2 / 3).min(area.height).max(12);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    let a = Rect::new(x, y, width, height);

    Clear.render(a, buf);

    let block = Block::bordered()
        .border_style(theme::accent_style())
        .title(format!(" {} ", title));
    let inner = block.inner(a);
    block.render(a, buf);
    inner
}

fn render_help(area: Rect, buf: &mut Buffer) {
    let inner = centered_box(area, buf, "Help");

    let lines = vec![
        Line::from(vec![Span::styled("Global", theme::title_style())]),
        Line::from("  Ctrl+S Save    Ctrl+Shift+S Save As    Ctrl+O Open    Ctrl+Q Quit"),
        Line::from("  F1 Help  F2 Sources  F3 Speakers  F4 Params  F5 Export"),
        Line::from("  Esc  Close / Cancel"),
        Line::from(""),
        Line::from(vec![Span::styled("Sentences", theme::title_style())]),
        Line::from("  j/k/g/G  Navigate    Enter  View attempt    Tab  Switch focus"),
        Line::from("  a  Add    e  Edit    c  Cycle speaker    d  Delete"),
        Line::from("  r  Run pipeline    R  Run all    Ctrl+J/K  Reorder"),
        Line::from(""),
        Line::from(vec![Span::styled("Attempt", theme::title_style())]),
        Line::from("  j/k  Navigate candidates    [1-9]/P  Preview span"),
        Line::from("  n  New attempt    s  Select    x  Delete"),
        Line::from("  Left/Right  Prev/Next attempt    Tab  Back to sentences"),
        Line::from(""),
        Line::from(vec![Span::styled("Sources (F2)", theme::title_style())]),
        Line::from("  a  Add    u  URL    c  Assign speaker    i  Index    z  Diarize"),
        Line::from("  d  Delete    r  Rename"),
        Line::from(""),
        Line::from(vec![Span::styled("Speakers (F3)", theme::title_style())]),
        Line::from("  a  Add    c  Clone    d  Delete"),
        Line::from(""),
        Line::from(vec![Span::styled("Playback", theme::title_style())]),
        Line::from("  Space  Pause/Play    s  Stop    Left/Right  Seek"),
        Line::from("  Up/Down  Volume"),
    ];

    let para = Paragraph::new(lines);
    para.render(inner, buf);
}

fn render_sources(area: Rect, buf: &mut Buffer, app: &App) {
    let inner = centered_box(area, buf, "Sources");

    if app.project.sources.is_empty() {
        let hint = Paragraph::new("   [a] add source   [u] url")
            .style(theme::dim_style())
            .centered();
        hint.render(inner, buf);
        return;
    }

    let items: Vec<ListItem> = app
        .project
        .sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let idx = if Some(i) == app.source_list_state.selected() {
                "┃"
            } else {
                " "
            };
            let label = crate::ui::widgets::truncate(&s.label, 20);
            let spk_label = app
                .project
                .speakers
                .iter()
                .find(|sp| sp.speaker_id == s.speaker_id)
                .map(|sp| sp.label.as_str())
                .unwrap_or("?");
            let dur = format_duration(s.duration_ms);
            let indexed = if s.indexed { " [I]" } else { "" };
            let diarized = if s.diarized { " [D]" } else { "" };
            let text = format!(
                "{}{}  {:<20}  spk:{:<12}  {}  {}{}",
                idx,
                i + 1,
                label,
                spk_label,
                dur,
                indexed,
                diarized
            );
            ListItem::new(text)
        })
        .collect();

    let list = List::new(items)
        .highlight_style(theme::selected_style())
        .highlight_symbol("");

    ratatui::widgets::StatefulWidget::render(list, inner, buf, &mut app.source_list_state.clone());

    let hint_area = Rect::new(
        inner.x,
        inner.y + inner.height.saturating_sub(1),
        inner.width,
        1,
    );
    let hint = Line::from(vec![Span::styled(
        "[a] add  [u] url  [c] spk  [d] delete  [r] rename  [i] index  [z] diarize",
        theme::dim_style(),
    )]);
    Paragraph::new(hint).render(hint_area, buf);
}

fn render_speakers(area: Rect, buf: &mut Buffer, app: &App) {
    let inner = centered_box(area, buf, "Speakers");

    if app.project.speakers.is_empty() {
        let hint = Paragraph::new("[a] add speaker")
            .style(theme::dim_style())
            .centered();
        hint.render(inner, buf);
        return;
    }

    let items: Vec<ListItem> = app
        .project
        .speakers
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let idx = if Some(i) == app.speaker_list_state.selected() {
                "┃"
            } else {
                " "
            };
            let ref_status = if s.ref_wav_path.is_some() {
                "[ref]"
            } else {
                "[no ref]"
            };
            let n_sources = app
                .project
                .sources
                .iter()
                .filter(|src| src.speaker_id == s.speaker_id)
                .count();
            let text = format!(
                "{}{}  {:<20}  {}src  {}",
                idx,
                i + 1,
                s.label,
                n_sources,
                ref_status,
            );
            ListItem::new(text)
        })
        .collect();

    let list = List::new(items)
        .highlight_style(theme::selected_style())
        .highlight_symbol("");

    ratatui::widgets::StatefulWidget::render(list, inner, buf, &mut app.speaker_list_state.clone());

    let hint_area = Rect::new(
        inner.x,
        inner.y + inner.height.saturating_sub(1),
        inner.width,
        1,
    );
    let hint = Line::from(vec![Span::styled(
        "[a] add  [c] clone  [d] delete  [p] preview",
        theme::dim_style(),
    )]);
    Paragraph::new(hint).render(hint_area, buf);
}

fn render_params(area: Rect, buf: &mut Buffer, app: &App) {
    let inner = centered_box(area, buf, "Parameters");

    let p = &app.project.global_params;
    let params: Vec<(&str, String, &str)> = vec![
        (
            "λ_dur",
            format_double(p.lambda_dur, 2),
            "Duration mismatch weight",
        ),
        (
            "λ_cut",
            format_double(p.lambda_cut, 3),
            "Cut boundary penalty",
        ),
        (
            "λ_contiguity",
            format_double(p.lambda_contiguity, 3),
            "Contiguity bonus per frame",
        ),
        (
            "n_candidates",
            p.n_candidates.to_string(),
            "TTS candidates to generate",
        ),
        (
            "keep",
            p.keep_candidates.to_string(),
            "Candidates to keep after CER selection",
        ),
    ];

    let lines: Vec<Line> = params
        .iter()
        .enumerate()
        .map(|(i, (name, val, desc))| {
            let marker = if i == app.param_index { "»" } else { " " };
            let name_span = Span::styled(format!("{} {:<15}", marker, name), theme::accent_style());
            let val_span = Span::styled(format!("{:<10}", val), theme::default_style());
            let desc_span = Span::styled(*desc, theme::dim_style());
            Line::from(vec![name_span, val_span, desc_span])
        })
        .collect();

    Paragraph::new(lines).render(inner, buf);

    let hint_area = Rect::new(
        inner.x,
        inner.y + inner.height.saturating_sub(1),
        inner.width,
        1,
    );
    let hint = Line::from(vec![Span::styled(
        "[↑/↓] select  [←/→] adjust  [r] reset",
        theme::dim_style(),
    )]);
    Paragraph::new(hint).render(hint_area, buf);
}

fn render_export(area: Rect, buf: &mut Buffer, app: &App) {
    let inner = centered_box(area, buf, "Export");

    let done_count = app
        .project
        .sentences
        .iter()
        .filter(|s| {
            s.selected_attempt()
                .map(|a| a.status.render == crate::project::StepStatus::Done)
                .unwrap_or(false)
        })
        .count();

    let selected_count = app
        .project
        .sentences
        .iter()
        .filter(|s| s.export_selected)
        .count();

    let video_label = if app.export_video { "Video" } else { "Audio only" };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!(
                    "Renderable: {}/{}  Selected: {}  Mode: {}",
                    done_count,
                    app.project.sentences.len(),
                    selected_count,
                    video_label,
                ),
                theme::accent_style(),
            ),
        ]),
        Line::from(""),
    ];

    if app.project.sentences.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            "No sentences yet",
            theme::dim_style(),
        )]));
    } else {
        for (i, s) in app.project.sentences.iter().enumerate() {
            let has_render = s
                .selected_attempt()
                .map(|a| a.status.render == crate::project::StepStatus::Done)
                .unwrap_or(false);
            let marker = if Some(i) == app.sentence_list_state.selected() {
                "\u{2503}"
            } else {
                " "
            };
            let export_mark = if s.export_selected { "[*]" } else { "[ ]" };
            let status = if has_render { "\u{2713}" } else { "\u{00b7}" };
            let text = crate::ui::widgets::truncate(&s.text, 40);
            let line = format!(
                "{} {} {} {:<40}",
                marker, export_mark, status, text
            );
            lines.push(Line::from(if s.export_selected && has_render {
                Span::styled(line, theme::success_style())
            } else if has_render {
                Span::styled(line, theme::default_style())
            } else {
                Span::styled(line, theme::dim_style())
            }));
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("[Space] ", theme::accent_style()),
        Span::raw("Toggle  "),
        Span::styled("[a] ", theme::accent_style()),
        Span::raw("Select all  "),
        Span::styled("[n] ", theme::accent_style()),
        Span::raw("Deselect all  "),
        Span::styled("[v] ", theme::accent_style()),
        Span::raw("Video mode"),
    ]));
    lines.push(Line::from(vec![
        Span::styled("[Enter] ", theme::accent_style()),
        Span::raw("Export  "),
        Span::styled("[Esc] ", theme::accent_style()),
        Span::raw("Close"),
    ]));

    Paragraph::new(lines).render(inner, buf);
}

fn format_duration(ms: i64) -> String {
    if ms == 0 {
        return "---".to_string();
    }
    let secs = ms as f64 / 1000.0;
    let m = (secs / 60.0) as i64;
    let s = secs % 60.0;
    format!("{}:{:05.2}", m, s)
}

fn format_double(val: f64, decimals: usize) -> String {
    let factor = 10f64.powi(decimals as i32);
    let rounded = (val * factor).round() / factor;
    format!("{:.prec$}", rounded, prec = decimals)
}
