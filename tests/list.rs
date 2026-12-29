use vexel::{CaretMode, ElementData, InputExpansion};

fn list_data(items: &[&str], selected: usize) -> ElementData {
    ElementData::ListData {
        items: items.iter().map(|s| s.to_string()).collect(),
        selected,
    }
}

fn selected(d: &ElementData) -> usize {
    let ElementData::ListData { selected, .. } = d else { panic!("не ListData") };
    *selected
}

#[test]
fn down_moves_and_clamps_at_last() {
    let mut d = list_data(&["a", "b", "c"], 1);
    d.list_down();
    assert_eq!(selected(&d), 2);
    d.list_down();
    assert_eq!(selected(&d), 2);
}

#[test]
fn up_clamps_at_zero() {
    let mut d = list_data(&["a", "b"], 0);
    d.list_up();
    assert_eq!(selected(&d), 0);
}

#[test]
fn replace_resets_selected_index() {
    let mut d = list_data(&["a", "b", "c"], 2);
    d.list_replace(&["x"]);
    assert_eq!(selected(&d), 0);
    assert_eq!(d.list_item(0), Some("x"));
    assert_eq!(d.list_item(1), None);
}

#[test]
fn item_out_of_range_gives_none() {
    let d = list_data(&["a", "b"], 0);
    assert_eq!(d.list_item(1), Some("b"));
    assert_eq!(d.list_item(5), None);
}

#[test]
fn selectable_len_trims_trailing_spaces() {
    let d = ElementData::TextData("ab   ".to_string());
    assert_eq!(d.selectable_len(), 2);
}

#[test]
fn selectable_len_of_empty_input_is_placeholder() {
    let d = ElementData::InputData {
        placeholder: "hint".to_string(),
        value: String::new(),
        caret: 0,
        caret_mode: CaretMode::Hidden,
        max_width: 26,
        max_height: 4,
        direction_expansion: InputExpansion::None,
    };
    assert_eq!(d.selectable_len(), 4);
}

#[test]
fn enter_clamps_stale_selected_and_skips_empty() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use vexel::events::dispatch;
    use vexel::render::Renderer;
    use vexel::{AppState, Element, Event, Style};

    let mut app = AppState::new();
    app.push_child(Element::list("l", &["a", "b"], Style::default()));
    let idx = app.cursor;
    if let ElementData::ListData { selected, .. } = &mut app.elements[idx].data {
        *selected = 5;
    }
    let hits = Rc::new(RefCell::new(Vec::<usize>::new()));
    let flag = hits.clone();
    if let Some(code) = app.elements[idx].code.as_mut() {
        code.on_select = Some(Box::new(move |_, sel| { flag.borrow_mut().push(sel); false }));
    }
    app.focused = idx;
    let renderer = Renderer::new();

    dispatch(Event::Enter, &mut app, &renderer);
    assert_eq!(hits.borrow().as_slice(), &[1]);

    if let ElementData::ListData { items, .. } = &mut app.elements[idx].data {
        items.clear();
    }
    dispatch(Event::Enter, &mut app, &renderer);
    assert_eq!(hits.borrow().as_slice(), &[1]);
}
