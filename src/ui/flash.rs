use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};

use crate::app::FlashLevel;
use crate::ui::theme;

/// Render a flash notification at the top of the given area.
pub fn render(area: Rect, buf: &mut Buffer, message: &str, level: &FlashLevel) {
    let style = match level {
        FlashLevel::Info => theme::accent_style(),
        FlashLevel::Error => theme::error_style(),
        FlashLevel::Success => theme::success_style(),
    };

    // Only use the top line of the area
    let flash_area = Rect::new(area.x, area.y, area.width, 1.min(area.height));
    let line = Line::from(message.to_string()).style(style);
    let p = Paragraph::new(line).centered();
    p.render(flash_area, buf);
}
