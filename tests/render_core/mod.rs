use crate::{AppState, Element, NamedColor, Style};
use super::{Buffer, Renderer};

#[test]
fn overlay_border_uses_outer_edges_and_overlay_background() {
    use crate::{Border, Color};

    let mut app = AppState::new();
    let fill = Color::Named(NamedColor::Blue);
    let line = Color::Named(NamedColor::Green);
    app.push_child(Element::container("modal", Style {
        width: Some(6), height: Some(4), background: Some(fill),
        border: Some(Border { width: 1, color: line }), ..Default::default()
    }));
    let overlay = app.cursor;
    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(10, 6);
    renderer.draw_frame(&app, 10, 6);
    let original = renderer.rect_of(overlay).unwrap();
    assert_eq!(renderer.front.cells[0].ch, '┌');

    app.overlay = Some(overlay);
    for background in [Some(fill), None] {
        app.elements[overlay].style.background = background;
        renderer.draw_frame(&app, 10, 6);
        let current = renderer.rect_of(overlay).unwrap();
        assert_eq!((current.x, current.y, current.w, current.h), (original.x, original.y, original.w, original.h));
        let rows = ["\u{1fb7d}▔▔▔▔\u{1fb7e}", "▏    ▕", "▏    ▕", "\u{1fb7c}▁▁▁▁\u{1fb7f}"];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let cell = renderer.front.cells[y * 10 + x];
                assert_eq!(cell.ch, ch);
                assert!(cell.bg == Some(background.unwrap_or(app.theme.background)));
                if ch != ' ' { assert!(cell.fg == line); }
            }
        }
    }

    renderer.modal_font = true;
    renderer.draw_frame(&app, 10, 6);
    for (offset, index) in [1, 15, 31, 10, 0, 5, 30, 35].into_iter().enumerate() {
        let cell = renderer.front.cells[index];
        assert_eq!(cell.ch as u32, 0xe112 + offset as u32);
        assert!(cell.fg == line && cell.bg == Some(app.theme.background));
    }
    app.overlay = None;
    renderer.draw_frame(&app, 10, 6);
    assert_eq!(renderer.front.cells[0].ch, '┌');
}


#[test]
fn semantic_text_uses_contrast_and_palette_overrides() {
    use crate::{Color, Rgb, Theme};
    use super::{to_ct, to_terminal};
    use crossterm::style::Color as TerminalColor;

    let dark = Theme::default();
    let mut light = Theme {
        background: Color::Rgb(Rgb { r: 235, g: 235, b: 230 }),
        ..Theme::default()
    };
    let role = NamedColor::Text;
    assert_ne!(to_ct(Color::Named(role), &dark), to_ct(Color::Named(role), &light));
    assert_eq!(to_terminal(dark.ink_on(role, light.background)), TerminalColor::Rgb { r: 18, g: 18, b: 18 });
    assert_eq!(to_terminal(light.ink_on(role, dark.background)), TerminalColor::Rgb { r: 240, g: 240, b: 240 });
    light.palette.insert(NamedColor::Accent, Color::Named(NamedColor::Magenta));
    assert_eq!(to_ct(Color::Named(NamedColor::Accent), &light), TerminalColor::DarkMagenta);
}
