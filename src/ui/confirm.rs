use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph, Widget};

use crate::ui::theme;

/// Render a centered confirmation dialog.
pub fn render(parent_area: Rect, buf: &mut Buffer, message: &str) {
    // Center a 50-wide, 5-tall box
    let width = 50u16.min(parent_area.width);
    let height = 5u16.min(parent_area.height);
    let x = parent_area.x + (parent_area.width - width) / 2;
    let y = parent_area.y + (parent_area.height - height) / 2;
    let area = Rect::new(x, y, width, height);

    // Clear background
    Clear.render(area, buf);

    let block = Block::bordered()
        .border_style(theme::accent_style())
        .title(" Confirm ");

    let inner = block.inner(area);
    block.render(area, buf);

    let msg = Line::from(message.to_string()).style(theme::default_style());
    let hint = Line::from("  [Enter] Yes  [Esc] No").style(theme::dim_style());

    let chunks = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(inner);
    Paragraph::new(msg).centered().render(chunks[0], buf);
    Paragraph::new(hint).centered().render(chunks[1], buf);
}
