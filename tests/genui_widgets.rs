use std::{cell::RefCell, rc::Rc};

use vexel::{AppState, Color, Event, NamedColor, events::dispatch, render::Renderer};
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
