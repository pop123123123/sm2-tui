use std::fs;
use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::app::App;
use crate::ui::theme;
use crate::ui::widgets::{self, SpanInfo};

pub fn render(area: Rect, buf: &mut Buffer, app: &App) {
    let attempt = match app.selected_attempt() {
        Some(a) => a,
        None => {
            let p = Paragraph::new("No attempt").style(theme::dim_style());
            p.render(area, buf);
            return;
        }
    };

    if attempt.plan_path.is_empty() || !Path::new(&attempt.plan_path).exists() {
        let p = Paragraph::new("No plan yet").style(theme::dim_style());
        p.render(area, buf);
        return;
    }

    let data = match fs::read_to_string(&attempt.plan_path) {
        Ok(d) => d,
        Err(_) => {
            let p = Paragraph::new("Failed to read plan").style(theme::red_style());
            p.render(area, buf);
            return;
        }
    };

    let plan: serde_json::Value = match serde_json::from_str(&data) {
        Ok(v) => v,
        Err(_) => {
            let p = Paragraph::new("Invalid plan JSON").style(theme::red_style());
            p.render(area, buf);
            return;
        }
    };

    let spans: Vec<SpanInfo> = match plan["spans"].as_array() {
        Some(arr) => arr
            .iter()
            .map(|s| SpanInfo {
                start_ms: s["start_ms"].as_i64().unwrap_or(0),
                end_ms: s["end_ms"].as_i64().unwrap_or(0),
                source_label: s["source_id"]
                    .as_i64()
                    .map(|id| {
                        app.project
                            .sources
                            .iter()
                            .find(|src| src.source_id == id)
                            .map(|s| s.label.clone())
                            .unwrap_or_else(|| format!("src:{}", id))
                    })
                    .unwrap_or_default(),
            })
            .collect(),
        None => vec![],
    };

    if spans.is_empty() {
        let p = Paragraph::new("Empty plan").style(theme::dim_style());
        p.render(area, buf);
        return;
    }

    let header = Line::from(vec![
        Span::styled("Spans ", theme::accent_style()),
        Span::styled(
            format!("({})", spans.len()),
            theme::dim_style(),
        ),
    ]);

    Paragraph::new(header).render(
        Rect::new(area.x, area.y, area.width, 1),
        buf,
    );

    let timeline_area = Rect::new(area.x, area.y + 1, area.width, 1.min(area.height.saturating_sub(1)));
    widgets::render_span_timeline(
        timeline_area,
        buf,
        &spans,
        app.previewing_span,
    );

    let remaining = area.height.saturating_sub(2);
    if remaining == 0 {
        return;
    }

    let detail_area = Rect::new(area.x, area.y + 2, area.width, remaining);
    let visible = (detail_area.height as usize).min(spans.len());
    let sel = app.previewing_span.unwrap_or(0).max(1).min(spans.len());
    let start = if sel > visible / 2 { sel - visible / 2 - 1 } else { 0 };

    let lines: Vec<Line> = spans
        .iter()
        .enumerate()
        .skip(start)
        .take(visible as usize)
        .map(|(i, s)| {
            let marker = if Some(i) == app.previewing_span {
                ">"
            } else {
                " "
            };
            let idx = format!("{} {:2}", marker, i + 1);
            let _dur = widgets::format_ms(s.end_ms - s.start_ms);
            let text = format!(
                " {}  {:<8}  {} → {}",
                idx,
                s.source_label,
                widgets::format_ms(s.start_ms),
                widgets::format_ms(s.end_ms),
            );
            if Some(i) == app.previewing_span {
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(text, theme::highlight_style()),
                ])
            } else {
                Line::from(Span::raw(text))
            }
        })
        .collect();

    Paragraph::new(lines).render(detail_area, buf);
}
