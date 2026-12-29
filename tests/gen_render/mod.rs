use crate::genui::mount;
use crate::events::dispatch;
use crate::{AppState, Element, Event, NamedColor, Style};

use super::{Buffer, Renderer};

mod markdown;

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
    renderer.front = Buffer::new(12, 5);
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
    renderer.front = Buffer::new(width, height);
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
    renderer.front.cells.chunks(usize::from(width))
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
    renderer.front = Buffer::new(width, height);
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
    let cell = renderer.front.cells[usize::from(right_rect.y) * usize::from(width) + usize::from(right_rect.x)];
    assert!(cell.fg == app.theme.color(NamedColor::BrightGreen));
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
    let measurements = |width| crate::layout::measure_tree(&app, width, 8);
    let wide = measurements(120);
    assert!(cards.iter().all(|&i| wide[i].w <= 30 && wide[i].y == wide[cards[0]].y));
    assert_eq!(wide[cards[3]].x, 90);
    let medium = measurements(80);
    assert_eq!(medium[cards[0]].y, medium[cards[1]].y);
    assert!(medium[cards[2]].y > medium[cards[1]].y);
    assert_eq!(medium[cards[2]].x, 0);

    renderer.front = Buffer::new(50, 8);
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
    renderer.front = Buffer::new(30, 15);
    renderer.draw_frame(&app, 30, 15);
    let rows = screen_rows(&renderer, 30);
    assert!(rows.iter().any(|row| row.contains("2 из 3")));
    assert!(rows.iter().any(|row| row.contains("[ ] Тесты")));
    let checkbox = renderer.rect_of(app.find_id("plan.item2").unwrap()).unwrap();
    dispatch(Event::Click { x: checkbox.x, y: checkbox.y }, &mut app, &renderer);
    renderer.draw_frame(&app, 30, 15);
    let rows = screen_rows(&renderer, 30);
    assert!(rows.iter().any(|row| row.contains("3 из 3")));
    assert!(rows.iter().any(|row| row.contains("[x] Тесты")));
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
    use crate::{CaretMode, ElementData, InputExpansion};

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
    renderer.front = Buffer::new(20, 3);
    renderer.draw_frame(&app, 20, 3);
    assert!(renderer.front.cells.iter().all(|c| c.ch != '\u{1b}'), "esc printed raw");
    assert_eq!(renderer.front.cells[0].ch, 'a');
    assert_eq!(renderer.front.cells[1].ch, ' '); // блок-каретка поверх «b»: esc не сдвигает колонку
}
