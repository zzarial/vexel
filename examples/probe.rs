// грузовой пробник: hit_test без терминала. реплицирует layout box_inputs
// (absolute rounded box + 4 relative инпута с mode 0..3) и печатает,
// какой элемент и с каким focus_mode получил бы точку курсора
use vexel::layout::measure_tree;
use vexel::{AppState, Border, Color, Element, FocusMode, InputExpansion, NamedColor, Position, Style};

fn idx(app: &AppState, id: &str) -> usize {
    app.elements.iter().position(|e| e.id == id).expect(id)
}

fn main() {
    let mut app = AppState::new();
    app.cursor = 0;
    app.push_child(Element::container_rounded("box_inputs", Style {
        x: 55,
        y: 2,
        width: Some(30),
        height: Some(18),
        position: Position::Absolute,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    let b = idx(&app, "box_inputs");
    let specs = [
        ("input_down", 18usize, FocusMode::None),
        ("input_right", 18, FocusMode::Click),
        ("input_both", 25, FocusMode::Move),
        ("input_none", 17, FocusMode::Chain),
    ];
    for (id, w, mode) in specs {
        app.cursor = b;
        let mut input = Element::input(id, "x", InputExpansion::Down, Style {
            x: 1,
            margin: 1,
            width: Some(w as u16),
            height: Some(3),
            border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlue) }),
            ..Default::default()
        });
        input.focus_mode = mode;
        app.push_child(input);
    }

    let rects = measure_tree(&app, 120, 40);
    // та же логика, что в Renderer::hit_test: с конца, нулевые не попадают
    let hit = |x: u16, y: u16| -> Option<usize> {
        let (x, y) = (x as u32, y as u32);
        rects.iter().rev()
            .find(|r| x >= r.x as u32 && x < r.x as u32 + r.w as u32 && y >= r.y as u32 && y < r.y as u32 + r.h as u32)
            .map(|r| r.index)
    };

    // точки: центры инпутов + зазоры/рамка бокса
    let points = [
        ("внутри input_down", 60u16, 5u16),
        ("внутри input_right", 60, 9),
        ("внутри input_both", 60, 13),
        ("внутри input_none", 60, 17),
        ("зазор над инпутами", 70, 3),
        ("зазор между 1 и 2", 70, 7),
        ("рамка бокса", 55, 10),
    ];
    for (name, x, y) in points {
        match hit(x, y) {
            Some(i) => println!(
                "{name:<22} ({x:>3},{y:>2}) -> {:<12} mode={:?} rect=({},{},{},{})",
                app.elements[i].id, app.elements[i].focus_mode,
                rects[i].x, rects[i].y, rects[i].w, rects[i].h,
            ),
            None => println!("{name:<22} ({x:>3},{y:>2}) -> None"),
        }
    }
}
