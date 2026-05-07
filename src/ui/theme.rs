use ratatui::style::{Color, Modifier, Style};

pub const BG: Color = Color::Black;
pub const FG: Color = Color::White;
pub const ACCENT: Color = Color::Cyan;
pub const ACCENT_DIM: Color = Color::Rgb(0, 100, 100);
pub const GREEN: Color = Color::Green;
pub const YELLOW: Color = Color::Yellow;
pub const RED: Color = Color::Red;
pub const GRAY: Color = Color::DarkGray;
pub const GRAY_LIGHT: Color = Color::Gray;
pub const BLUE: Color = Color::Blue;
pub const PURPLE: Color = Color::Magenta;

pub fn default_style() -> Style {
    Style::default().fg(FG).bg(BG)
}
pub fn accent_style() -> Style {
    Style::default().fg(ACCENT)
}
pub fn dim_style() -> Style {
    Style::default().fg(GRAY)
}
pub fn green_style() -> Style {
    Style::default().fg(GREEN)
}
pub fn yellow_style() -> Style {
    Style::default().fg(YELLOW)
}
pub fn red_style() -> Style {
    Style::default().fg(RED)
}
pub fn highlight_style() -> Style {
    Style::default().fg(BG).bg(ACCENT)
}
pub fn selected_style() -> Style {
    Style::default().fg(BG).bg(ACCENT)
}
pub fn error_style() -> Style {
    Style::default().fg(RED).add_modifier(Modifier::BOLD)
}
pub fn success_style() -> Style {
    Style::default().fg(GREEN).add_modifier(Modifier::BOLD)
}
pub fn title_style() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}
pub fn border_style() -> Style {
    Style::default().fg(ACCENT_DIM)
}
