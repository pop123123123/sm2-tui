use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Gauge, Widget};

/// Render the progress bar at the bottom.
pub fn render(area: Rect, buf: &mut Buffer, step: &str, percent: u16, label: &str) {
    let display = format!(" {} {} ", step, label);
    Gauge::default()
        .gauge_style(Style::default().fg(Color::Cyan).bg(Color::DarkGray))
        .percent(percent)
        .label(display)
        .render(area, buf);
}
