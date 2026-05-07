use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::app::InputState;
use crate::ui::theme;

pub fn render(area: Rect, buf: &mut Buffer, state: &InputState) {
    let height = 3u16.min(area.height);
    let y = area.y + area.height - height;
    let popup_area = Rect::new(area.x, y, area.width, height);

    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(popup_area);

    let prompt_span = Span::styled(&state.prompt, theme::accent_style());

    let cursor = state.cursor.min(state.buffer.len());
    let cursor_floor = state.buffer.floor_char_boundary(cursor);
    let before = &state.buffer[..cursor_floor];
    let at = state.buffer[cursor_floor..]
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| " ".to_string());
    let after_start = if at.as_str() != " " {
        (cursor_floor + at.len()).min(state.buffer.len())
    } else {
        cursor_floor.min(state.buffer.len())
    };
    let after = &state.buffer[after_start..];

    let mut input_spans = vec![
        Span::raw(before),
        Span::styled(at, theme::highlight_style()),
        Span::raw(after),
    ];

    if input_spans.is_empty() {
        input_spans.push(Span::styled("_", theme::dim_style()));
    }

    let hint = Line::from(" [Enter] confirm  [Esc] cancel").style(theme::dim_style());

    Paragraph::new(Line::from(prompt_span)).render(chunks[0], buf);
    Paragraph::new(Line::from(input_spans)).render(chunks[1], buf);
    Paragraph::new(hint).render(chunks[2], buf);
}
