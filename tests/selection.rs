use vexel::events::delete_selection;
use vexel::{AppState, Element, ElementData, InputExpansion, Style};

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
