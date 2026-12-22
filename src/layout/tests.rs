use super::{content_inset, measure, measure_tree};
use crate::{AppState, Element, InputExpansion};
use crate::style::{Border, Style};

#[test]
fn measure_tree_covers_all_elements() {
    let mut app = AppState::new();
    app.push_child(Element::text("t", "hi", Style::default()));
    let rects = measure_tree(&app, 80, 24);
    assert_eq!(rects.len(), app.elements.len());
    assert_eq!((rects[0].x, rects[0].y, rects[0].w, rects[0].h), (0, 0, 80, 24));
}

#[test]
fn content_inset_border_plus_padding() {
    let mut el = Element::text("t", "x", Style::default());
    assert_eq!(content_inset(&el), 0);
    el.style.padding = 2;
    assert_eq!(content_inset(&el), 2);
    el.style.border = Some(Border { width: 1, color: crate::style::Color::WHITE });
    assert_eq!(content_inset(&el), 3);
}

#[test]
fn input_with_expansion_down_grows_lines() {
    let mut app = AppState::new();
    let input = Element::input(
        "i",
        "1234567890123",
        InputExpansion::Down,
        Style { width: Some(10), ..Default::default() },
    );
    app.push_child(input);
    let rects = measure_tree(&app, 80, 24);
    // placeholder 13 символов при ширине 10 -> 2 строки текста
    assert_eq!(rects[1].h, 2);
}

#[test]
fn measure_clamps_size_to_zone() {
    let el = Element::text("t", "x", Style { width: Some(50), height: Some(10), ..Default::default() });
    assert_eq!(measure(&el, 80, 24), (50, 10));
    assert_eq!(measure(&el, 30, 5), (30, 5));
}
