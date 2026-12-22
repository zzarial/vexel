use vexel::{CaretMode, ElementData, InputExpansion};

fn input_data(value: &str, caret: usize) -> ElementData {
    ElementData::InputData {
        placeholder: String::new(),
        value: value.to_string(),
        caret,
        caret_mode: CaretMode::Hidden,
        max_width: 26,
        max_height: 4,
        direction_expansion: InputExpansion::None,
    }
}

fn state(d: &ElementData) -> (String, usize) {
    let ElementData::InputData { value, caret, .. } = d else { panic!("не InputData") };
    (value.clone(), *caret)
}

#[test]
fn insert_in_middle() {
    let mut d = input_data("ace", 1);
    d.input_insert('b');
    assert_eq!(state(&d), ("abce".to_string(), 2));
}

#[test]
fn insert_at_end() {
    let mut d = input_data("ab", 2);
    d.input_insert('z');
    assert_eq!(state(&d), ("abz".to_string(), 3));
}

#[test]
fn insert_clamps_caret_beyond_end() {
    let mut d = input_data("abc", 10);
    d.input_insert('x');
    assert_eq!(state(&d), ("abcx".to_string(), 4));
}

#[test]
fn backspace_in_middle() {
    let mut d = input_data("abc", 2);
    d.input_backspace();
    assert_eq!(state(&d), ("ac".to_string(), 1));
}

#[test]
fn backspace_at_zero_noop() {
    let mut d = input_data("abc", 0);
    d.input_backspace();
    assert_eq!(state(&d), ("abc".to_string(), 0));
}

#[test]
fn delete_under_caret() {
    let mut d = input_data("abc", 0);
    d.input_delete();
    assert_eq!(state(&d), ("bc".to_string(), 0));
}

#[test]
fn delete_at_end_noop() {
    let mut d = input_data("abc", 3);
    d.input_delete();
    assert_eq!(state(&d), ("abc".to_string(), 3));
}

#[test]
fn caret_left_clamps_at_zero() {
    let mut d = input_data("abc", 0);
    d.input_caret_left();
    assert_eq!(state(&d).1, 0);
}

#[test]
fn caret_right_clamps_at_end() {
    let mut d = input_data("abc", 3);
    d.input_caret_right();
    assert_eq!(state(&d).1, 3);
}

#[test]
fn home_sets_caret_to_zero() {
    let mut d = input_data("abc", 2);
    d.input_caret_home();
    assert_eq!(state(&d).1, 0);
}

#[test]
fn end_sets_caret_to_len() {
    let mut d = input_data("abc", 0);
    d.input_caret_end();
    assert_eq!(state(&d), ("abc".to_string(), 3));
}

#[test]
fn paste_moves_caret_after_text() {
    let mut d = input_data("ac", 1);
    d.input_paste("bxx");
    assert_eq!(state(&d), ("abxxc".to_string(), 4));
}
