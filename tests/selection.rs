use std::cell::Cell;
use std::rc::Rc;

use vexel::events::delete_selection;
use vexel::render::Renderer;
use vexel::{AppState, Element, ElementData, Event, InputExpansion, Style};

fn input_app(value: &str) -> (AppState, usize) {
    let mut app = AppState::new();
    app.push_child(Element::input("i", "", InputExpansion::None, Style::default()));
    let idx = app.cursor;
    if let ElementData::InputData { value: v, .. } = &mut app.elements[idx].data {
        *v = value.to_string();
    }
    (app, idx)
}

#[test]
fn delete_selection_fires_on_change() {
    let (mut app, idx) = input_app("abcdef");
    let changes = Rc::new(Cell::new(0u32));
    let flag = changes.clone();
    if let Some(code) = app.elements[idx].code.as_mut() {
        code.on_change = Some(Box::new(move |_, _| { flag.set(flag.get() + 1); false }));
    }
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 4));
    assert!(delete_selection(&mut app));
    assert_eq!(changes.get(), 1);
    let ElementData::InputData { value, .. } = &app.elements[idx].data else { panic!() };
    assert_eq!(value, "aef");
}

#[test]
fn shift_down_at_last_row_keeps_position() {
    let (mut app, idx) = input_app("你好");
    app.focused = idx;
    app.anchor = Some((idx, 2));
    app.head = Some((idx, 2));
    let renderer = Renderer::new();
    vexel::events::dispatch(Event::ShiftDown, &mut app, &renderer);
    // ряд один: caret_step уехал бы с конца строки на последний символ
    assert_eq!(app.head, Some((idx, 2)));
}

#[test]
fn paste_replaces_selection() {
    let (mut app, idx) = input_app("abcdef");
    app.focused = idx;
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 4));
    let renderer = Renderer::new();
    vexel::events::dispatch(Event::Paste("XY".into()), &mut app, &renderer);
    let ElementData::InputData { value, caret, .. } = &app.elements[idx].data else { panic!() };
    assert_eq!(value, "aXYef");
    assert_eq!(*caret, 3);
}

#[test]
fn paste_without_selection_inserts() {
    let (mut app, idx) = input_app("abc");
    app.focused = idx;
    if let ElementData::InputData { caret, .. } = &mut app.elements[idx].data {
        *caret = 1;
    }
    let renderer = Renderer::new();
    vexel::events::dispatch(Event::Paste("X".into()), &mut app, &renderer);
    let ElementData::InputData { value, .. } = &app.elements[idx].data else { panic!() };
    assert_eq!(value, "aXbc");
}

#[test]
fn shift_end_uses_head_element_length() {
    let (mut app, idx) = input_app("abcdef");
    app.focused = idx;
    app.cursor = 0;
    app.push_child(Element::text("t", "abcd", Style::default()));
    let t_idx = app.cursor;
    app.anchor = Some((t_idx, 1));
    app.head = Some((t_idx, 1));
    let renderer = Renderer::new();
    vexel::events::dispatch(Event::ShiftEnd, &mut app, &renderer);
    // старый код брал длину value focused-инпута (6), а не head-элемента
    assert_eq!(app.head, Some((t_idx, 4)));
}

#[test]
fn delete_cut_range_and_sets_caret() {
    let (mut app, idx) = input_app("abcdef");
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 4));
    assert!(delete_selection(&mut app));
    let ElementData::InputData { value, caret, .. } = &app.elements[idx].data else { panic!() };
    assert_eq!(value, "aef");
    assert_eq!(*caret, 1);
    assert_eq!((app.anchor, app.head), (None, None));
}

#[test]
fn delete_reverse_direction_same_result() {
    let (mut app, idx) = input_app("abcdef");
    app.anchor = Some((idx, 4));
    app.head = Some((idx, 1));
    assert!(delete_selection(&mut app));
    let ElementData::InputData { value, caret, .. } = &app.elements[idx].data else { panic!() };
    assert_eq!(value, "aef");
    assert_eq!(*caret, 1);
}

#[test]
fn delete_no_selection_is_false() {
    let (mut app, _) = input_app("abc");
    assert!(!delete_selection(&mut app));
}

#[test]
fn delete_zero_width_is_false() {
    let (mut app, idx) = input_app("abc");
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 1));
    assert!(!delete_selection(&mut app));
}

#[test]
fn delete_different_elements_is_false() {
    let (mut app, idx) = input_app("abc");
    app.anchor = Some((idx, 0));
    app.head = Some((idx + 1, 2));
    assert!(!delete_selection(&mut app));
}

#[test]
fn delete_on_system_text_is_false() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "readonly", Style::default()));
    let idx = app.cursor;
    app.anchor = Some((idx, 0));
    app.head = Some((idx, 4));
    assert!(!delete_selection(&mut app));
    let ElementData::TextData(text) = &app.elements[idx].data else { panic!() };
    assert_eq!(text, "readonly");
}
