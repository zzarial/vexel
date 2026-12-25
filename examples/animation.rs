use std::time::Instant;
use vexel::{AppState, Color, Element, ElementCode, NamedColor, Style};

fn main() -> std::io::Result<()> {
    let mut app = AppState::new();
    let mut bar = Element::label(
        "bar",
        "",
        Style {
            height: Some(1),
            background: Some(Color::Named(NamedColor::Cyan)),
            ..Style::default()
        },
    );
    let start = Instant::now();
    bar.code = Some(ElementCode {
        on_tick: Some(Box::new(move |app, index| {
            let step = (start.elapsed().as_millis() / 50 % 40) as u16;
            let width = 1 + step.min(40 - step);
            let style = &mut app.elements[index].style;
            if style.width != Some(width) {
                style.width = Some(width);
                app.dirty = true;
            }
            false
        })),
        ..Default::default()
    });
    app.push_child(bar);
    app.run()
}
