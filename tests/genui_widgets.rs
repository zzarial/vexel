use std::{cell::RefCell, rc::Rc};

use vexel::{AppState, Color, ElementData, Event, NamedColor, Rgb, events::dispatch, render::Renderer};
use vexel_genui::{GenEvent, Registry};

fn mount(source: &str) -> (AppState, Rc<RefCell<Vec<GenEvent>>>) {
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let mut registry = Registry::new();
    registry.on_event(move |_, event| sink.borrow_mut().push(event));
    registry.mount(&mut app, 0, source).unwrap();
    (app, events)
}

fn click(app: &mut AppState, r: &Renderer, id: &str, column: u16) {
    let rect = r.rect_of(app.find_id(id).unwrap()).unwrap();
    assert!(rect.w > column && rect.h > 0, "{id}");
    dispatch(
        Event::Click {
            x: rect.x + column,
            y: rect.y,
        },
        app,
        r,
    );
}

fn frame(app: &AppState, r: &mut Renderer, w: u16) -> Vec<String> {
    r.draw_frame(app, w, 32)
        .cells
        .chunks(usize::from(w))
        .map(|row| row.iter().map(|cell| cell.ch).collect())
        .collect()
}

#[test]
fn table_sorts_numbers_and_drops_trailing_columns_at_narrow_widths() {
    let (mut app, _) =
        mount("::vexel\ntable id=perf columns=\"Test;ms\" rows=\"slow;30|fast;2|next;10\"\n::end");
    let mut r = Renderer::new();
    assert!(frame(&app, &mut r, 28)[1].starts_with("slow"));
    click(&mut app, &r, "perf.header", 15);
    let asc = frame(&app, &mut r, 28);
    assert!(asc[0].contains('↑'));
    for (row, name) in asc[1..4].iter().zip(["fast", "next", "slow"]) {
        assert!(row.starts_with(name), "{row}");
    }
    click(&mut app, &r, "perf.header", 15);
    assert!(frame(&app, &mut r, 28)[1].starts_with("slow"));
    let narrow = frame(&app, &mut r, 8);
    assert!(!narrow[0].contains("ms") && !narrow[1].contains("30"));
    assert!(narrow[1].starts_with("slow"));
}

#[test]
fn diff_keeps_context_folded_until_clicked_and_preserves_escaped_pipes() {
    let (mut app, _) = mount(
        r#"::vexel
diff id=patch path="src/lib.rs" lines="=one|=two|=middle|=four|=five|- old|+ a \| b"
::end"#,
    );
    let mut r = Renderer::new();
    let before = frame(&app, &mut r, 40);
    assert!(!before.iter().any(|row| row.contains("middle")));
    assert!(before.iter().any(|row| row.contains("+ a | b")));
    assert!(
        r.prepared_frame()
            .cells
            .iter()
            .any(|cell| cell.ch == '+' && cell.fg == Color::Named(NamedColor::Success))
    );
    click(&mut app, &r, "patch.context2", 0);
    assert!(
        frame(&app, &mut r, 40)
            .iter()
            .any(|row| row.contains("middle"))
    );
}

#[test]
fn confirmations_emit_only_one_event() {
    let (mut app, events) = mount(
        "::vexel\nconfirm id=apply title=Apply text=Patch\nconfirm id=skip title=Apply text=Patch\n::end",
    );
    let mut r = Renderer::new();
    frame(&app, &mut r, 40);
    click(&mut app, &r, "apply.confirm", 0);
    click(&mut app, &r, "apply.confirm", 0);
    frame(&app, &mut r, 40);
    click(&mut app, &r, "skip.cancel", 0);
    let events = events.borrow();
    let actions: Vec<_> = events
        .iter()
        .map(|event| (event.id.as_str(), event.action.as_str()))
        .collect();
    assert_eq!(actions, [("apply", "confirm"), ("skip", "cancel")]);
}

#[test]
fn reopening_a_tree_branch_keeps_nested_expansion_and_selects_a_path() {
    let (mut app, events) =
        mount("::vexel\ntree id=files paths=\"src/render/draw.rs|src/state.rs\"\n::end");
    let mut r = Renderer::new();
    assert!(
        !frame(&app, &mut r, 40)
            .iter()
            .any(|row| row.contains("draw.rs"))
    );
    click(&mut app, &r, "files.node1.label", 0);
    frame(&app, &mut r, 40);
    click(&mut app, &r, "files.node2.label", 2);
    assert!(
        frame(&app, &mut r, 40)
            .iter()
            .any(|row| row.contains("draw.rs"))
    );
    click(&mut app, &r, "files.node1.label", 0);
    assert!(
        !frame(&app, &mut r, 40)
            .iter()
            .any(|row| row.contains("draw.rs"))
    );
    click(&mut app, &r, "files.node1.label", 0);
    frame(&app, &mut r, 40);
    click(&mut app, &r, "files.node3", 0);
    let events = events.borrow();
    assert_eq!(events[0].id, "files");
    assert_eq!(events[0].value.as_deref(), Some("src/render/draw.rs"));
}

#[test]
fn filter_list_selects_original_items_using_mouse_or_keyboard() {
    let (mut app, events) =
        mount("::vexel\nfilter_list id=commands items=\"Build|Сборка|Сборщик\"\n::end");
    let mut r = Renderer::new();
    frame(&app, &mut r, 40);
    click(&mut app, &r, "commands.query", 0);
    dispatch(Event::Paste("сБОР".into()), &mut app, &r);
    let filtered = frame(&app, &mut r, 40);
    assert!(!filtered.iter().any(|row| row.contains("Build")));
    dispatch(Event::Down, &mut app, &r);
    dispatch(Event::Enter, &mut app, &r);
    click(&mut app, &r, "commands.items", 0);
    let events = events.borrow();
    let values: Vec<_> = events.iter().map(|event| event.value.as_deref()).collect();
    assert_eq!(values, [Some("Сборщик"), Some("Сборка")]);
}

#[test]
fn heatmap_shows_relative_intensity_and_timeline_shows_status() {
    let (app, _) = mount(concat!(
        "::vexel\nheatmap columns=\"Mon;Tue\" rows=\"AM;PM\" values=\"0;4|2;1\"\n",
        "timeline events=\"10:00,ok,Done|10:01,error,Failed\"\n::end",
    ));
    let mut r = Renderer::new();
    let rows = frame(&app, &mut r, 22);
    assert!(rows[0].contains("Mon") && rows[0].contains("Tue"));
    assert!(rows[1].contains("AM") && rows[1].contains('·') && rows[1].contains('█'));
    assert!(rows[2].contains("PM") && rows[2].contains('▒'));
    assert!(rows[3].contains("✓ 10:00") && rows[4].contains("× 10:01"));
    let narrow = frame(&app, &mut r, 1);
    assert_eq!(&narrow[0..3], ["…", "█", "▒"]);
}

#[test]
fn malformed_widgets_do_not_leave_partial_elements() {
    let mut app = AppState::new();
    let errors = vexel_genui::mount(
        &mut app,
        0,
        concat!(
            "::vexel\ntable columns=\"A;B\" rows=\"only A\"\nheatmap values=\"1;2|3\"\n",
            "tree paths=\"a//b\"\ntimeline events=\"later,unknown,Invalid\"\n",
            "filter_list items=\"one||two\"\ndiff lines=\"unknown\"\n",
            "confirm title=Missing\n::end",
        ),
    )
    .unwrap_err();
    assert_eq!(errors.len(), 7);
    assert_eq!(app.elements.len(), 1);
}

#[test]
fn cartesian_axes_keep_their_color_where_points_cross() {
    for widget in ["line", "scatter"] {
        let source = format!("::vexel\n{widget} points=\"0,0|1,2|3,0\"\n::end");
        let (app, _) = mount(&source);
        let mut r = Renderer::new();
        let cells = &r.draw_frame(&app, 32, 8).cells;
        let muted = Color::Named(NamedColor::Muted);
        assert!(cells.chunks(32).all(|row| row[0].fg == muted));
        assert!(cells[7 * 32..].iter().all(|cell| cell.fg == muted));
        assert!(
            cells
                .iter()
                .any(|cell| cell.fg == Color::Named(NamedColor::Accent))
        );
    }
}

#[test]
fn function_and_histogram_show_the_requested_axis_values() {
    let (app, _) = mount(concat!(
        "::vexel\nfunction expr=\"1/x\" xmin=-2 xmax=2 ymin=-3 ymax=3\n",
        "histogram values=\"0,2,12\" yticks=\"0,6,12\"\n::end",
    ));
    let mut r = Renderer::new();
    let rows = frame(&app, &mut r, 32);
    assert!(rows[0].starts_with('3') && rows[7].starts_with("-3"));
    assert!(rows[8].contains("-2") && rows[8].trim_end().ends_with('2'));
    assert!(rows[9].starts_with("12┤"));
    assert!(rows[12].starts_with(" 6┤"));
    assert!(rows[16].contains('0') && rows[16].contains('2') && rows[16].contains("12"));
    let cells = &r.prepared_frame().cells;
    let accent = Color::Rgb(Rgb { r: 68, g: 157, b: 171 });
    assert!(
        cells[..8 * 32]
            .chunks(32)
            .any(|row| row[..16].iter().any(|cell| cell.fg == accent))
    );
    assert!(
        cells[..8 * 32]
            .chunks(32)
            .any(|row| row[18..].iter().any(|cell| cell.fg == accent))
    );
}

#[test]
fn diff_numbers_removed_and_added_lines_and_highlights_the_code() {
    let (app, _) = mount(
        r#"::vexel
diff path="greet.js" lines="= function greet() {|-   console.log(\"old\");|+   console.log(\"new\");|= }"
::end"#,
    );
    let mut r = Renderer::new();
    let rows = frame(&app, &mut r, 44);
    assert!(rows[1].starts_with("1   function"));
    assert!(rows[2].starts_with("2 -   console"));
    assert!(rows[3].starts_with("2 +   console"));
    assert!(rows[4].starts_with("3   }"));
    let cells = &r.prepared_frame().cells;
    assert!(cells[44 + 4].fg == Color::Named(NamedColor::Accent));
    assert!(cells[44 + 13].fg == Color::Named(NamedColor::Warning));
    assert!(cells[88 + 2].fg == Color::Named(NamedColor::Danger));
    assert!(cells[132 + 2].fg == Color::Named(NamedColor::Success));
}

#[test]
fn function_axes_are_continuous_and_only_axis_dots_are_muted() {
    let (app, _) = mount("::vexel\nfunction id=plot expr=x xmin=-2 xmax=2 ymin=-2 ymax=2\n::end");
    let mut r = Renderer::new();
    let cells = &r.draw_frame(&app, 24, 9).cells;
    let muted = Color::Named(NamedColor::Muted);
    let accent = Color::Rgb(Rgb { r: 68, g: 157, b: 171 });
    let mut curve = false;
    for (y, row) in cells.chunks_exact(24).take(8).enumerate() {
        for (x, cell) in row.iter().enumerate().skip(3) {
            let mask = u8::from(y == 4) * 0x09 | u8::from(x == 13) * 0xb8;
            if mask != 0 {
                assert_eq!(u32::from(cell.ch), 0x2800 + u32::from(mask));
                assert!(cell.fg == muted);
            } else if ('⠁'..='⣿').contains(&cell.ch) {
                assert!(cell.fg == accent);
                curve = true;
            }
        }
    }
    assert!(curve);
    let ElementData::LayeredCanvasData(paint) = &app.elements[app.find_id("plot").unwrap()].data
    else {
        panic!("expected layered plot");
    };
    let mut crossing = false;
    paint(24, 9, &app.theme, &mut |_, _, cell, layer| {
        if let Some(layer) = layer {
            assert!(cell.fg == muted);
            assert!(Color::Rgb(layer.color) == accent);
            assert_eq!((u32::from(cell.ch) - 0x2800) as u8 & layer.mask, 0);
            crossing = true;
        }
    });
    assert!(crossing);
}
