use vexel::{Border, Color, NamedColor, Style};

pub(super) fn button_style(x: i16, width: u16) -> Style {
    Style {
        x,
        width: Some(width),
        height: Some(3),
        border: Some(Border {
            width: 1,
            color: Color::Named(NamedColor::BrightBlack),
        }),
        ..Style::default()
    }
}

pub(super) fn scroll_text_style() -> Style {
    Style {
        x: 1,
        ..Style::default()
    }
}
