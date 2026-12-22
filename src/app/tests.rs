use super::*;
use crate::{Element, Style};

#[test]
fn sel_range_forward_and_backward_same() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "abc", Style::default()));
    let idx = app.cursor;
    app.anchor = Some((idx, 0));
    app.head = Some((idx, 2));
    assert_eq!(app.sel_range(idx), Some((0, 2)));
    app.anchor = Some((idx, 2));
    app.head = Some((idx, 0));
    assert_eq!(app.sel_range(idx), Some((0, 2)));
}

#[test]
fn sel_range_clamps_end_to_text() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "abc", Style::default()));
    let idx = app.cursor;
    app.anchor = Some((idx, 0));
    app.head = Some((idx, 99));
    assert_eq!(app.sel_range(idx), Some((0, 3)));
}

#[test]
fn sel_range_different_elements_none() {
    let mut app = AppState::new();
    app.push_child(Element::text("a", "aaa", Style::default()));
    app.push_child(Element::text("b", "bbb", Style::default()));
    app.anchor = Some((1, 0));
    app.head = Some((2, 1));
    assert_eq!(app.sel_range(1), None);
}

#[test]
fn sel_range_zero_width_is_empty_interval() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "abc", Style::default()));
    let idx = app.cursor;
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 1));
    // Some((x, x)) безопасно: is_selected с start <= pos < end никогда не сработает
    assert_eq!(app.sel_range(idx), Some((1, 1)));
}

#[test]
fn push_child_nests_sibling_joins_current() {
    let mut app = AppState::new();
    app.push_child(Element::text("a", "x", Style::default()));
    // второй push_child уходит ВНУТРЬ первого: cursor едет в созданный элемент
    app.push_child(Element::text("nested", "y", Style::default()));
    assert_eq!(app.elements[2].parent, 1);
    // push_sibling поднимается на ОДИН уровень: сосед «nested», а не уровень «a»
    app.push_sibling(Element::text("sib", "z", Style::default()));
    assert_eq!(app.elements[3].parent, 1);
    assert_eq!(app.elements[1].children, vec![2, 3]);
    assert_eq!(app.elements[0].children, vec![1]);
}
