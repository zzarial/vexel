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
