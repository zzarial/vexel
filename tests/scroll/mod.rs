use crate::events::dispatch;
use crate::{AppState, Border, Color, Element, Event, Style};

use super::{Buffer, Renderer};

#[test]
fn scroll_clips_text_and_mouse_to_the_same_viewport() {
    let mut app = AppState::new();
    app.push_child(Element::container(
        "viewport",
        Style {
            x: 1,
            width: Some(4),
            height: Some(4),
            border: Some(Border {
                width: 1,
                color: Color::WHITE,
            }),
            ..Default::default()
        },
    ));
    app.set_scrollable(1, true);
    app.push_child(Element::text("content", "aabbccdd", Style::default()));

    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(8, 6);
    renderer.draw_frame(&app, 8, 6);
    let wheel = Event::Scroll {
        x: 2,
        y: 1,
        delta: 8,
    };
    dispatch(wheel.clone(), &mut app, &renderer);
    renderer.draw_frame(&app, 8, 6);

    assert_eq!(renderer.front.cells[10].ch, 'c');
    assert_eq!(renderer.front.cells[18].ch, 'd');
    assert_eq!(renderer.front.cells[2].ch, '─');
    assert_eq!(renderer.front.cells[26].ch, '─');
    assert_eq!(renderer.hit_test(2, 1), Some(2));
    assert_eq!(renderer.hit_test(2, 3), Some(1));

    dispatch(Event::MouseDown { x: 2, y: 1 }, &mut app, &renderer);
    assert_eq!(app.anchor, Some((2, 4)));
    app.dirty = false;
    dispatch(wheel, &mut app, &renderer);
    assert!(!app.dirty);
    assert_eq!(app.anchor, Some((2, 4)));
}

#[test]
fn wheel_moves_parent_after_nested_viewport_reaches_its_edge() {
    let mut app = AppState::new();
    app.push_child(Element::container(
        "outer",
        Style {
            height: Some(4),
            ..Default::default()
        },
    ));
    app.set_scrollable(1, true);
    app.push_child(Element::container(
        "inner",
        Style {
            height: Some(2),
            ..Default::default()
        },
    ));
    app.set_scrollable(2, true);
    app.push_child(Element::text(
        "inner_content",
        "abcdefgh",
        Style {
            width: Some(2),
            ..Default::default()
        },
    ));
    app.cursor = 1;
    app.push_child(Element::text(
        "outer_content",
        "below",
        Style {
            height: Some(4),
            ..Default::default()
        },
    ));

    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(8, 6);
    renderer.draw_frame(&app, 8, 6);
    let wheel = Event::Scroll {
        x: 0,
        y: 0,
        delta: 2,
    };
    dispatch(wheel.clone(), &mut app, &renderer);
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'e');

    dispatch(wheel, &mut app, &renderer);
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'b');
    assert_eq!(renderer.hit_test(0, 0), Some(4));
}

#[test]
fn shrinking_content_clamps_offset_before_it_grows_again() {
    let mut app = AppState::new();
    app.push_child(Element::container(
        "viewport",
        Style {
            height: Some(2),
            ..Default::default()
        },
    ));
    app.set_scrollable(1, true);
    app.push_child(Element::text(
        "content",
        "abcdef",
        Style {
            width: Some(1),
            ..Default::default()
        },
    ));
    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(8, 6);
    renderer.draw_frame(&app, 8, 6);
    dispatch(
        Event::Scroll {
            x: 0,
            y: 0,
            delta: 4,
        },
        &mut app,
        &renderer,
    );
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'e');

    let mut content = crate::clone_element(&app.elements[2]);
    content.data = crate::ElementData::TextData("ab".into());
    app.update_element(content);
    renderer.draw_frame(&app, 8, 6);
    app.elements[2].data = crate::ElementData::TextData("abcdef".into());
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'a');
}

#[test]
fn auto_sized_groups_keep_each_child_in_the_scroll_flow() {
    let mut app = AppState::new();
    app.push_child(Element::container(
        "viewport",
        Style {
            height: Some(2),
            width: Some(2),
            ..Default::default()
        },
    ));
    app.set_scrollable(1, true);
    app.push_child(Element::container("group", Style::default()));
    app.push_child(Element::label("heading", "ab", Style::default()));
    app.push_sibling(Element::text("paragraph", "cdef", Style::default()));

    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(8, 6);
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'a');
    assert_eq!(renderer.front.cells[8].ch, 'c');

    dispatch(
        Event::Scroll {
            x: 0,
            y: 0,
            delta: 1,
        },
        &mut app,
        &renderer,
    );
    renderer.draw_frame(&app, 8, 6);
    assert_eq!(renderer.front.cells[0].ch, 'c');
    assert_eq!(renderer.front.cells[8].ch, 'e');
}

#[test]
fn wrapped_words_keep_mouse_offsets_after_scroll() {
    let mut app = AppState::new();
    app.push_child(Element::container("box", Style { height: Some(2), ..Style::default() }));
    app.set_scrollable(1, true);
    app.push_child(Element::text("text", "раз два три", Style::default()));
    let mut renderer = Renderer::new();
    renderer.front = Buffer::new(6, 2);
    renderer.draw_frame(&app, 6, 2);
    assert_eq!(renderer.front.cells[6].ch, 'д');
    dispatch(Event::Scroll { x: 0, y: 0, delta: 1 }, &mut app, &renderer);
    renderer.draw_frame(&app, 6, 2);
    assert_eq!(renderer.front.cells[6].ch, 'т');
    dispatch(Event::MouseDown { x: 1, y: 0 }, &mut app, &renderer);
    dispatch(Event::MouseDrag { x: 2, y: 1 }, &mut app, &renderer);
    assert_eq!(app.sel_range(2), Some((5, 10)));
}
