use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::ui::theme;

/// Render the top status bar showing project info, counts, and current params.
pub fn render(
    area: Rect,
    buf: &mut Buffer,
    project_name: &str,
    n_sources: usize,
    n_speakers: usize,
    n_sentences: usize,
    lambda_dur: f64,
    lambda_cut: f64,
    lambda_contiguity: f64,
) {
    let mut spans = vec![
        Span::styled(project_name.to_string(), theme::title_style()),
        Span::raw("  "),
        Span::styled(format!("src:{}", n_sources), theme::dim_style()),
        Span::raw("  "),
        Span::styled(format!("spk:{}", n_speakers), theme::dim_style()),
        Span::raw("  "),
        Span::styled(format!("sents:{}", n_sentences), theme::dim_style()),
        Span::raw("  "),
    ];

    // Lambda params on the right — just append with padding
    let lambda_text = format!(
        "λ d={:.2} c={:.3} g={:.3}",
        lambda_dur, lambda_cut, lambda_contiguity
    );
    // Pad to right-align
    let total_width = area.width as usize;
    let current_width: usize = spans.iter().map(|s| s.width()).sum::<usize>() + lambda_text.len();

    let padding = if total_width > current_width + 2 {
        total_width - current_width - 2
    } else {
        2
    };

    spans.push(Span::raw(" ".repeat(padding)));
    spans.push(Span::styled(lambda_text, theme::dim_style()));

    let line = Line::from(spans);
    let p = Paragraph::new(line).style(theme::default_style());
    p.render(area, buf);
}
