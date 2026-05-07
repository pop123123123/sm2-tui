use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, Paragraph, Widget};

use crate::app::App;
use crate::ui::theme;

pub fn render(area: Rect, buf: &mut Buffer, app: &App) {
    let block = Block::bordered()
        .border_style(theme::border_style())
        .title(" Sentences ");
    let inner = block.inner(area);
    block.render(area, buf);

    if app.project.sentences.is_empty() {
        let hint = Paragraph::new("[a] add sentence")
            .style(theme::dim_style())
            .centered();
        hint.render(inner, buf);
        return;
    }

    let items: Vec<ListItem> = app
        .project
        .sentences
        .iter()
        .map(|s| {
            let icon = app.sentence_status_icon(s);
            let text = format!("{} {}", icon, s.text);
            let item = ListItem::new(Line::from(Span::styled(text, theme::default_style())));
            item
        })
        .collect();

    let list = List::new(items)
        .highlight_style(theme::selected_style())
        .highlight_symbol("");

    ratatui::widgets::StatefulWidget::render(
        list,
        inner,
        buf,
        &mut app.sentence_list_state.clone(),
    );
}
