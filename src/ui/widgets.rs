use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Span;
use ratatui::widgets::Widget;

/// Span info for the timeline display
#[derive(Debug, Clone)]
pub struct SpanInfo {
    pub start_ms: i64,
    pub end_ms: i64,
    pub source_label: String,
}

/// Render a horizontal span timeline bar.
/// Each span is rendered as a filled block proportional to its duration.
/// The selected span index is highlighted.
pub fn render_span_timeline(
    area: Rect,
    buf: &mut Buffer,
    spans: &[SpanInfo],
    selected: Option<usize>,
) {
    if spans.is_empty() || area.width == 0 {
        return;
    }

    let total_ms: i64 = spans.iter().map(|s| s.end_ms - s.start_ms).sum();
    if total_ms <= 0 {
        return;
    }

    let bar_width = area.width as i64;
    let mut x = area.x;

    for (i, span) in spans.iter().enumerate() {
        let span_dur = span.end_ms - span.start_ms;
        let span_w = ((span_dur * bar_width) / total_ms).max(1) as u16;
        let span_w = span_w.min(area.width.saturating_sub(x - area.x));

        if span_w == 0 {
            continue;
        }

        let color = if Some(i) == selected {
            Color::Yellow
        } else {
            Color::Green
        };

        let fill = "█".repeat(span_w as usize);
        Span::styled(fill, Style::default().fg(color)).render(Rect::new(x, area.y, span_w, 1), buf);

        x += span_w;
    }
}

/// Status icon for a sentence step.
pub fn step_icon(status: &str) -> &'static str {
    match status {
        "done" => "✓",
        "running" => "~",
        "error" => "!",
        _ => "·",
    }
}

/// Truncate a string to max_chars, appending "..." if truncated.
pub fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{}...", truncated)
    }
}

/// Format milliseconds as mm:ss.ms or mm:ss
pub fn format_ms(ms: i64) -> String {
    let total_secs = ms as f64 / 1000.0;
    let minutes = (total_secs / 60.0) as i64;
    let secs = total_secs % 60.0;
    format!("{}:{:05.2}", minutes, secs)
}

/// Format a duration in ms as mm:ss.ms, or "---" if zero.
pub fn format_duration(ms: i64) -> String {
    if ms == 0 {
        return "---".to_string();
    }
    let secs = ms as f64 / 1000.0;
    let m = (secs / 60.0) as i64;
    let s = secs % 60.0;
    format!("{}:{:05.2}", m, s)
}

/// Format a f64 with a given number of decimals.
pub fn format_double(val: f64, decimals: usize) -> String {
    let factor = 10f64.powi(decimals as i32);
    let rounded = (val * factor).round() / factor;
    format!("{:.prec$}", rounded, prec = decimals)
}
