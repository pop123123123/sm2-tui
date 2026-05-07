use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::ui::theme;

pub fn render(area: Rect, buf: &mut Buffer, playing_label: Option<&str>) {
    if let Some(label) = playing_label {
        let line = Line::from(vec![
            Span::styled("\u{25b6} ", theme::success_style()),
            Span::styled(label, theme::accent_style()),
            Span::styled(
                "  [Space] pause  [s] stop  [\u{2190}/\u{2192}] seek  [\u{2191}/\u{2193}] vol",
                theme::dim_style(),
            ),
        ]);
        let p = Paragraph::new(line).style(theme::default_style());
        p.render(area, buf);
        return;
    }

    let hints = vec![
        ("a", "add"),
        ("e", "edit"),
        ("c", "spk"),
        ("d", "del"),
        ("r", "run"),
        ("n", "new"),
        ("x", "del"),
        ("p", "play"),
        ("Tab", "att"),
        ("^J/K", "move"),
        ("F2", "srcs"),
        ("F3", "spkrs"),
        ("F4", "param"),
        ("F5", "export"),
        ("^S", "save"),
        ("^ShiftS", "as"),
        ("^O", "open"),
        ("^Q", "quit"),
    ];

    let mut spans = Vec::new();
    for (i, (key, desc)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(*key, theme::accent_style()));
        spans.push(Span::styled(format!(":{}", desc), theme::dim_style()));
    }

    let line = Line::from(spans);
    let p = Paragraph::new(line).style(theme::default_style());
    p.render(area, buf);
}
