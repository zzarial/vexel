use vexel::{AppState, Element, Style};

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
fn sel_range_crosses_text_with_the_same_class_in_both_directions() {
    let mut app = AppState::new();
    for (id, class) in [("first", "note"), ("other", ""), ("middle", "note"), ("last", "note")] {
        let mut element = Element::text(id, "abcd", Style::default());
        element.class = class.into();
        app.cursor = 0;
        app.push_child(element);
    }

    for (anchor, head) in [((1, 2), (4, 1)), ((4, 1), (1, 2))] {
        app.anchor = Some(anchor);
        app.head = Some(head);
        assert_eq!(app.sel_range(1), Some((2, 4)));
        assert_eq!(app.sel_range(2), None);
        assert_eq!(app.sel_range(3), Some((0, 4)));
        assert_eq!(app.sel_range(4), Some((0, 1)));
    }

    app.delete_element(3);
    assert_eq!(app.sel_range(3), None);
}

#[test]
fn class_style_applies_to_existing_and_new_elements() {
    let mut app = AppState::new();
    let mut first = Element::text("first", "one", Style::default());
    first.class = "note".into();
    app.push_child(first);

    app.set_class_style("note", Style { width: Some(10), ..Style::default() });
    let mut second = Element::text("second", "two", Style::default());
    second.class = "note".into();
    app.push_sibling(second);
    app.push_sibling(Element::text("plain", "three", Style::default()));
    assert_eq!(app.elements[1].style.width, Some(10));
    assert_eq!(app.elements[2].style.width, Some(10));
    assert_eq!(app.elements[3].style.width, None);
}

#[test]
fn sel_range_zero_width_is_empty_interval() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "abc", Style::default()));
    let idx = app.cursor;
    app.anchor = Some((idx, 1));
    app.head = Some((idx, 1));
    assert_eq!(app.sel_range(idx), Some((1, 1)));
}

#[test]
fn push_child_nests_sibling_joins_current() {
    let mut app = AppState::new();
    app.push_child(Element::text("a", "x", Style::default()));
    app.push_child(Element::text("nested", "y", Style::default()));
    assert_eq!(app.elements[2].parent, 1);
    app.push_sibling(Element::text("sib", "z", Style::default()));
    assert_eq!(app.elements[3].parent, 1);
    assert_eq!(app.elements[1].children, vec![2, 3]);
    assert_eq!(app.elements[0].children, vec![1]);
}
