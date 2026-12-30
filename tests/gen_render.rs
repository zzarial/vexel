use vexel_genui::mount;
use vexel::events::dispatch;
use vexel::{AppState, Color, Element, Event, NamedColor, Style};

use vexel::render::Renderer;

#[path = "gen_render/markdown.rs"]
mod markdown;

#[test]
fn clicking_a_scrolled_list_selects_the_visible_item_once() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = AppState::new();
    app.push_child(Element::container("viewport", Style {
        height: Some(3), ..Default::default()
    }));
    app.set_scrollable(app.cursor, true);
    let selections = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&selections);
    let mut list = Element::list("list", &["one", "two", "three"], Style {
        height: Some(4), ..Default::default()
    });
    list.code.as_mut().unwrap().on_select = Some(Box::new(move |_, row| {
        recorded.borrow_mut().push(row);
        true
    }));
    app.push_child(list);

    let mut renderer = Renderer::new();
    renderer.draw_frame(&app, 12, 5);
    dispatch(Event::Scroll { x: 0, y: 0, delta: 1 }, &mut app, &renderer);
    renderer.draw_frame(&app, 12, 5);
    dispatch(Event::MouseDown { x: 0, y: 0 }, &mut app, &renderer);
    dispatch(Event::MouseUp { x: 0, y: 0 }, &mut app, &renderer);
    dispatch(Event::MouseUp { x: 0, y: 2 }, &mut app, &renderer);
    assert_eq!(*selections.borrow(), [1]);
    renderer.draw_frame(&app, 12, 5);
    assert!(screen_rows(&renderer, 12)[0].contains("▪ two"));
}

fn draw_program(stream: &str, width: u16, height: u16) -> Vec<String> {
    let app = program_app(stream);
    let mut renderer = Renderer::new();
    renderer.draw_frame(&app, width, height);
    screen_rows(&renderer, width)
}

fn program_app(stream: &str) -> AppState {
    let mut app = AppState::new();
    app.push_child(Element::container("response", Style::default()));
    let parent = app.cursor;
    app.set_scrollable(parent, true);
    mount(&mut app, parent, stream).unwrap();
    app
}

fn screen_rows(renderer: &Renderer, width: u16) -> Vec<String> {
    renderer.prepared_frame().cells.chunks(usize::from(width))
        .map(|row| row.iter().map(|cell| cell.ch).collect())
        .collect()
}

#[test]
fn budget_aligns_values_and_preserves_the_total_at_narrow_widths() {
    let stream = concat!(
        "::vexel\n",
        "card title=\"Смета\"\n",
        "pair label=\"AMOLED-дисплей\" value=\"2 100 ₽\"\n",
        "divider\n",
        "pair label=\"Итого\" value=\"2 100 ₽\" total=true\n",
        "::end\n",
    );
    for width in [20, 56] {
        let rows = draw_program(stream, width, 12);
        let price_rows: Vec<_> = rows.iter().filter(|row| row.contains("2 100 ₽")).collect();
        assert_eq!(price_rows.len(), 2, "{rows:?}");
        assert!(price_rows[0].contains("AMOLED"));
        assert!(price_rows[1].contains("Итого"));
        let price_col = |row: &str| row.split_once("2 100 ₽").unwrap().0.chars().count();
        assert_eq!(price_col(price_rows[0]), price_col(price_rows[1]));
        assert!(rows.iter().any(|row| row.contains("│ ─────")));
    }
}

#[test]
fn quiz_checks_a_click_and_allows_retry() {
    let mut app = program_app(concat!(
        "::vexel\n",
        "card title=\"Проверка знаний\"\n",
        "badge label=\"Rust · Основы\"\n",
        "quiz id=rust question=\"Что может содержать None?\" ",
        "options=\"Result|Option|Vec\" correct=2 explanation=\"Option содержит Some(T) или None.\"\n",
        "::end\n",
    ));
    let (width, height) = (55, 24);
    let mut renderer = Renderer::new();
    renderer.draw_frame(&app, width, height);
    let rows = screen_rows(&renderer, width);
    for text in ["Rust · Основы", "Что может содержать None?", "Result", "Option", "Vec"] {
        assert!(rows.iter().any(|row| row.contains(text)), "missing {text:?}: {rows:?}");
    }
    let wrong = app.find_id("rust.option1").unwrap();
    let right = app.find_id("rust.option2").unwrap();
    let wrong_rect = renderer.rect_of(wrong).unwrap();
    let right_rect = renderer.rect_of(right).unwrap();

    dispatch(Event::Click { x: wrong_rect.x + 1, y: wrong_rect.y + 1 }, &mut app, &renderer);
    renderer.draw_frame(&app, width, height);
    let rows = screen_rows(&renderer, width);
    assert!(rows.iter().any(|row| row.contains("Неверно. Попробуйте ещё раз.")));
    assert!(rows[usize::from(wrong_rect.y + 1)].contains("Ошибка"));

    dispatch(Event::Click { x: right_rect.x + 1, y: right_rect.y + 1 }, &mut app, &renderer);
    renderer.draw_frame(&app, width, height);
    let rows = screen_rows(&renderer, width);
    assert!(rows.iter().any(|row| row.contains("Верно. Option содержит Some(T) или None.")));
    assert!(rows[usize::from(right_rect.y + 1)].contains("Верно"));
    assert!(!rows[usize::from(wrong_rect.y + 1)].contains("Ошибка"));
    let cell = renderer.prepared_frame().cells[usize::from(right_rect.y) * usize::from(width) + usize::from(right_rect.x)];
    assert!(cell.fg == Color::Named(NamedColor::Success));
}

#[test]
fn gallery_wraps_cards_and_scrolls_the_whole_page() {
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    app.push_child(Element::label("top", "Верх страницы", Style { height: Some(3), ..Default::default() }));
    app.push_sibling(Element::grid("gallery", 4, 28, Style::default()));
    let parent = app.cursor;
    mount(&mut app, parent, concat!(
        "::vexel\ncard id=one title=\"Один\"\ncard id=two title=\"Два\"\n",
        "card id=three title=\"Три\"\ncard id=four title=\"Четыре\"\n::end\n",
    )).unwrap();
    let cards = ["one", "two", "three", "four"].map(|id| app.find_id(id).unwrap());
    let mut renderer = Renderer::new();
    let measurements = |width| vexel::layout::measure_tree(&app, width, 8);
    let wide = measurements(120);
    assert!(cards.iter().all(|&i| wide[i].w <= 30 && wide[i].y == wide[cards[0]].y));
    assert_eq!(wide[cards[3]].x, 90);
    let medium = measurements(80);
    assert_eq!(medium[cards[0]].y, medium[cards[1]].y);
    assert!(medium[cards[2]].y > medium[cards[1]].y);
    assert_eq!(medium[cards[2]].x, 0);

    renderer.draw_frame(&app, 50, 8);
    assert!(!screen_rows(&renderer, 50).iter().any(|line| line.contains("Четыре")));
    dispatch(Event::Scroll { x: 2, y: 1, delta: 100 }, &mut app, &renderer);
    renderer.draw_frame(&app, 50, 8);
    assert!(screen_rows(&renderer, 50).iter().any(|line| line.contains("Четыре")));
    let fourth = renderer.rect_of(cards[3]).unwrap();
    assert!(fourth.y < 8 && fourth.h > 0);
}

#[test]
fn todo_updates_progress_when_a_visible_item_is_clicked() {
    let mut app = program_app(concat!(
        "::vexel\ncard title=\"План\"\n",
        "todo id=plan items=\"Исходники|Тесты|Демо\" checked=\"1,3\"\n::end\n",
    ));
    let mut renderer = Renderer::new();
    renderer.draw_frame(&app, 30, 15);
    let rows = screen_rows(&renderer, 30);
    assert!(rows.iter().any(|row| row.contains("2 из 3")));
    assert!(rows.iter().any(|row| row.contains("☐ Тесты")));
    let checkbox = renderer.rect_of(app.find_id("plan.item2").unwrap()).unwrap();
    let mark = usize::from(checkbox.y) * 30 + usize::from(checkbox.x);
    assert!(renderer.prepared_frame().cells[mark].fg == Color::Named(NamedColor::Accent));
    dispatch(Event::MouseDown { x: checkbox.x, y: checkbox.y }, &mut app, &renderer);
    dispatch(Event::MouseUp { x: checkbox.x, y: checkbox.y }, &mut app, &renderer);
    renderer.draw_frame(&app, 30, 15);
    let rows = screen_rows(&renderer, 30);
    assert!(rows.iter().any(|row| row.contains("3 из 3")));
    assert!(rows.iter().any(|row| row.contains("✓ Тесты")));
    assert!(renderer.prepared_frame().cells[mark].fg == Color::Named(NamedColor::Success));
}

#[test]
fn diagram_keeps_parallel_nodes_on_the_same_level() {
    let rows = draw_program(concat!(
        "::vexel\ncard title=\"Поток\"\n",
        "diagram steps=\"Источник|Парсер;Токены|Экран\"\n::end\n",
    ), 28, 25);
    assert!(rows.iter().any(|row| row.contains("Парсер") && row.contains("Токены")), "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.contains('↓')).count(), 2);
    assert!(rows.iter().any(|row| row.contains("Источник")));
    assert!(rows.iter().any(|row| row.contains("Экран")));
}

#[test]
fn genui_cards_render_their_contents_in_the_scroll_area() {
    let rows = draw_program(concat!(
        "::vexel\n",
        "card title=\"Бюджет\"\n",
        "stat title=\"Всего\" value=\"3 200\"\n",
        "bar label=\"Грамматика\" value=4 max=10\n",
        "button label=\"Обновить\" action=refresh\n",
        "text \"Пояснение\"\n",
        "checkbox label=\"Показывать детали\" checked=true\n",
        "input placeholder=\"Введите текст\"\n",
        "::end\n",
    ), 60, 20);

    let expected = [
        "Бюджет", "Всего", "3 200", "Грамматика ███", "Обновить",
        "Пояснение", "[x] Показывать детали", "Введите текст",
    ];
    let mut remaining = rows.iter();
    for text in expected {
        assert!(remaining.any(|row| row.contains(text)), "missing {text:?}: {rows:?}");
    }
}

#[test]
fn caret_on_control_char_draws_block_space() {
    use vexel::{CaretMode, ElementData, InputExpansion};

    let mut app = AppState::new();
    app.push_child(Element::input("in", "", InputExpansion::None, Style {
        height: Some(1), ..Default::default()
    }));
    let idx = app.cursor;
    if let ElementData::InputData { value, caret, caret_mode, .. } = &mut app.elements[idx].data {
        *value = "a\u{1b}b".into();
        *caret = 1;
        *caret_mode = CaretMode::OnFocus;
    }
    app.focused = idx;

    let mut renderer = Renderer::new();
    renderer.draw_frame(&app, 20, 3);
    assert!(renderer.prepared_frame().cells.iter().all(|c| c.ch != '\u{1b}'), "esc printed raw");
    assert_eq!(renderer.prepared_frame().cells[0].ch, 'a');
    assert_eq!(renderer.prepared_frame().cells[1].ch, ' '); // блок-каретка поверх «b»: esc не сдвигает колонку
}

#[test]
fn charts_rasterize_at_each_frame_width() {
    let app = program_app(concat!(
        "::vexel\n",
        "line points=\"0,0|1,1|2,0\"\n",
        "scatter points=\"0,1|2,3\"\n",
        "histogram values=\"1,4,2\"\n",
        "donut values=\"40,35,25\"\n",
        "gauge value=64\n",
        "gantt tasks=\"Build,0,4|Test,2,6\"\n",
        "flowchart nodes=\"a,0,0,Start|b,100,100,?Ready\" edges=\"a,b\"\n",
        "::end",
    ));
    for width in [1, 16, 40] {
        let mut r = Renderer::new();
        let frame = r.draw_frame(&app, width, 54);
        assert_eq!(frame.cells.len(), usize::from(width) * 54);
        let rows = screen_rows(&r, width);
        let dots = |rows: &[String]| rows.iter().flat_map(|row| row.chars())
            .filter(|ch| ('\u{2801}'..='\u{28ff}').contains(ch)).count();
        assert!(dots(&rows[..8]) > 0);
        assert!(dots(&rows[8..16]) > 0);
        assert!(dots(&rows[24..31]) > 0);
        if width > 1 {
            assert!(rows[16..24].iter().any(|row| row.contains('█')));
            assert!(rows[31..38].iter().any(|row| row.contains("64%")));
            assert!(rows[38..40].iter().any(|row| row.contains("Build") && row.contains('━')));
            assert!(rows[40..].iter().any(|row| row.contains('↓')));
        }
    }
}

#[test]
fn slider_sends_changes_from_drag_and_keyboard() {
    use std::{cell::RefCell, rc::Rc};
    use vexel_genui::{Chart, Registry, set_chart};

    let changes = Rc::new(RefCell::new(Vec::new()));
    let mut registry = Registry::new();
    registry.on_event({
        let changes = changes.clone();
        move |app, event| {
            assert_eq!(event.id, "control");
            assert_eq!(event.action, "change");
            let value: u8 = event.value.unwrap().parse().unwrap();
            changes.borrow_mut().push(value);
            assert!(set_chart(app, "meter", Chart::Gauge(f64::from(value))));
        }
    });
    let mut app = AppState::new();
    registry.mount(&mut app, 0, concat!(
        "::vexel\nslider id=control label=Load min=0 max=100 value=50\n",
        "gauge id=meter value=50\n::end",
    )).unwrap();
    let mut r = Renderer::new();
    r.draw_frame(&app, 21, 12);
    dispatch(Event::MouseDown { x: 10, y: 1 }, &mut app, &r);
    dispatch(Event::MouseDrag { x: 15, y: 2 }, &mut app, &r);
    dispatch(Event::MouseUp { x: 15, y: 1 }, &mut app, &r);
    dispatch(Event::Right, &mut app, &r);
    r.draw_frame(&app, 21, 12);
    assert_eq!(*changes.borrow(), [75, 76]);
    assert!(screen_rows(&r, 21).iter().any(|row| row.contains("76%")));
}

#[test]
fn invalid_charts_leave_no_partial_elements() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\nline id=bad points=\"1,NaN\"\n",
        "donut id=empty values=\"0,0\"\n",
        "gantt id=reverse tasks=\"Demo,2,1\"\n",
        "graph id=unknown nodes=\"a,0,0,A\" edges=\"a,b\"\n",
        "slider id=out label=Volume min=0 max=100 value=101\n::end",
    )).unwrap_err();
    assert_eq!(errors.len(), 5);
    assert_eq!(app.elements.len(), 1);
}

#[test]
fn choice_keeps_one_selected_option_and_changes_the_body() {
    let mut app = program_app(concat!(
        "::vexel\nchoice id=format labels=\"One|Two\" pages=\"First|Second\"\n::end",
    ));
    let mut r = Renderer::new();
    r.draw_frame(&app, 32, 12);
    let tab = r.rect_of(app.find_id("format.tab2").unwrap()).unwrap();
    dispatch(Event::Click { x: tab.x, y: tab.y }, &mut app, &r);
    r.draw_frame(&app, 32, 12);
    let rows = screen_rows(&r, 32).join("\n");
    assert!(rows.contains("○ One"));
    assert!(rows.contains("● Two"));
    assert!(rows.contains("Second"));
}

#[test]
fn placeholder_stays_out_of_mouse_and_keyboard_selection() {
    use vexel::{CaretMode, ElementData, InputExpansion};

    let mut app = AppState::new();
    let mut input = Element::input("field", "你好 hint", InputExpansion::None, Style {
        height: Some(2), ..Style::default()
    });
    let ElementData::InputData { caret_mode, .. } = &mut input.data else { panic!() };
    *caret_mode = CaretMode::OnFocus;
    app.push_child(input);
    let index = app.cursor;
    let mut r = Renderer::new();
    r.draw_frame(&app, 20, 3);
    for event in [
        Event::MouseDown { x: 4, y: 0 },
        Event::MouseDrag { x: 7, y: 0 },
        Event::MouseUp { x: 7, y: 0 },
        Event::ShiftRight,
        Event::ShiftEnd,
        Event::Down,
    ] {
        dispatch(event, &mut app, &r);
        assert!(app.anchor.is_none() && app.head.is_none());
        assert!(matches!(&app.elements[index].data, ElementData::InputData { caret: 0, .. }));
    }
    assert_eq!(app.focused, index);
    dispatch(Event::Key('你'), &mut app, &r);
    assert!(matches!(&app.elements[index].data, ElementData::InputData { caret: 1, value, .. } if value == "你"));
}

#[test]
fn text_variants_and_copy_button_keep_semantic_palette_roles() {
    let app = program_app(concat!(
        "::vexel\n",
        "text id=heading variant=heading background=surface \"Heading\"\n",
        "text id=note variant=muted background=#C0FFEE \"Note\"\n",
        "tabs id=install labels=\"Linux|Windows\" pages=\"Install A|Install B\" copy=true\n",
        "::end",
    ));
    let mut r = Renderer::new();
    r.draw_frame(&app, 40, 18);
    let cells = &r.prepared_frame().cells;
    assert!(cells.iter().any(|c| c.ch == 'H' && c.bold
        && c.fg == Color::Named(NamedColor::Text)
        && c.bg == Some(Color::Named(NamedColor::Surface))));
    assert!(cells.iter().any(|c| c.ch == 'N' && c.fg == Color::Named(NamedColor::Muted)
        && c.bg == Some(Color::Rgb(vexel::Rgb { r: 192, g: 255, b: 238 }))));
    assert!(cells.iter().any(|c| c.ch == 'К' && c.bold
        && c.bg == Some(Color::Named(NamedColor::Accent))));
}

#[test]
fn diagrams_and_notices_render_with_stock_terminal_symbols() {
    let rows = draw_program(concat!(
        "::vexel\nnotice kind=warn title=Warning text=Details\n",
        "flowchart nodes=\"a,0,0,Start|b,100,100,?Ready\" edges=\"a,b\"\n::end",
    ), 30, 16);
    let screen = rows.join("\n");
    assert!(screen.contains("! Warning") && screen.contains('↓') && screen.contains('─'));
    assert!(screen.contains('│') && screen.contains('◆'));
    assert!(!screen.chars().any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{2800}'..='\u{28ff}')));
}
