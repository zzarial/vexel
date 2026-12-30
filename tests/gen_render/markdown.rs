use super::{Renderer, screen_rows};
use vexel::events::dispatch;
use vexel_genui::Registry;
use vexel_markdown::MdStream;
use vexel::{AppState, Color, ElementData, Event, NamedColor, RichText, Theme};

fn message(chunks: impl IntoIterator<Item = impl AsRef<str>>) -> AppState {
    let (mut stream, inbox, errors) = MdStream::new();
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    let registry = Registry::new();
    for chunk in chunks {
        stream.feed(chunk.as_ref()).unwrap();
        inbox.drain(&mut app, 0, &registry);
    }
    stream.finish().unwrap();
    inbox.drain(&mut app, 0, &registry);
    assert_eq!(errors.try_iter().count(), 0);
    app
}

fn frame(app: &AppState, width: u16, height: u16) -> Renderer {
    let mut renderer = Renderer::new();
    renderer.draw_frame(app, width, height);
    renderer
}

fn rich(app: &AppState, index: usize) -> &RichText {
    let ElementData::RichTextData(text) = &app.elements[index].data else { panic!() };
    text
}

#[test]
fn markdown_tables_stream_with_alignment_and_inline_formats() {
    let source = concat!(
        "Перед\n\n| Задача | Статус | Время |\n",
        "| --- | :---: | ---: |\n",
        "| **График** | `A\\|B` | 45 мин |\n",
        "| 界 | Да | 7 | лишнее |\n\n",
        "После"
    );
    let app = message([source]);
    let streamed = message(source.chars().map(|ch| ch.to_string()));
    let wide = frame(&app, 40, 12);
    assert!(frame(&streamed, 40, 12).prepared_frame().cells == wide.prepared_frame().cells);
    assert_eq!(streamed.elements[0].children, [1, 2, 3]);
    let rows = screen_rows(&wide, 40);
    assert_eq!(rows[3].trim_end(), "──────  ──────  ──────");
    assert_eq!(rows[3], rows[5]);
    assert!(rows[4].contains("График   A|B    45 мин"), "{rows:?}");
    assert!(rows[6].contains("  Да         7") && !rows[6].contains("лишнее"), "{rows:?}");
    let cells = &wide.prepared_frame().cells;
    assert!(cells[2 * 40].fg == Color::Named(NamedColor::Warning));
    assert!(cells[3 * 40].fg == Color::Named(NamedColor::Outline));
    assert!(cells[4 * 40].bold);
    assert!(cells[4 * 40 + 9].fg == Color::Named(NamedColor::BrightYellow));
    assert!(rows.iter().any(|row| row.trim() == "После"));
    let narrow = screen_rows(&frame(&app, 5, 12), 5);
    assert!(narrow[4].contains('…'));
}

#[test]
fn malformed_table_delimiter_keeps_the_paragraph() {
    let app = message(["A | B\n--- | invalid\nТекст"]);
    assert_eq!(rich(&app, 1).text, "A | B --- | invalid Текст");
}

#[test]
fn split_emphasis_updates_one_paragraph_in_place() {
    let (mut stream, inbox, _) = MdStream::new();
    let registry = Registry::new();
    let mut app = AppState::new();
    stream.feed("Это **бол").unwrap();
    inbox.drain(&mut app, 0, &registry);
    let id = app.elements[1].id.clone();
    assert_eq!(rich(&app, 1).text, "Это **бол");
    app.dirty = false;
    stream.feed("д** и *курсив*").unwrap();
    inbox.drain(&mut app, 0, &registry);
    assert!(app.dirty);
    assert_eq!(app.elements[0].children, [1]);
    assert_eq!(app.elements[1].id, id);
    let text = rich(&app, 1);
    assert_eq!(text.text, "Это болд и курсив");
    assert_eq!(text.spans[0].range, 4..8);
    assert!(text.spans[0].style.bold());
    assert!(text.spans[1].style.italic());
    stream.feed("\nпродолжение\n\nновый абзац").unwrap();
    stream.finish().unwrap();
    inbox.drain(&mut app, 0, &registry);
    assert_eq!(rich(&app, 1).text, "Это болд и курсив продолжение");
    assert_eq!(rich(&app, 2).text, "новый абзац");
    assert_eq!((app.cursor, app.prev), (0, 0));
}

#[test]
fn every_character_boundary_renders_the_same_frame() {
    let source = concat!(
        "# Заголовок\r\nТекст **жирный**  \r\nи _курсив_.\n\n",
        "> Цитата\n- Родитель\n  + Вложенный\n1. Номер\n- [x] Да\n",
        "\n---\nТема\n===\n[ссылка](https://example.org/a(b))\n",
        "````rust\n```vex\n**текст**\n```\n````\n",
        "```vex\ncard title=Виджет\ntext id=inside \"Тело\"\n```\nКонец"
    );
    let reference = message([source]);
    let expected = frame(&reference, 40, 40).prepared_frame().cells.clone();
    let compare = |actual: AppState| {
        assert_eq!(actual.elements.len(), reference.elements.len());
        assert!(actual.find_id("inside").is_some());
        assert!(frame(&actual, 40, 40).prepared_frame().cells == expected);
    };
    for (offset, _) in source.char_indices() {
        compare(message([&source[..offset], &source[offset..]]));
    }
    compare(message(source.chars().map(|ch| ch.to_string())));
    let rows: Vec<_> =
        expected.chunks(40).map(|row| row.iter().map(|c| c.ch).collect::<String>()).collect();
    for value in [
        "Заголовок",
        "│ Цитата",
        "  • Вложенный",
        "1. Номер",
        "[x] Да",
        "```vex",
        "**текст**",
        "Конец",
    ] {
        assert!(rows.iter().any(|row| row.contains(value)), "{value}: {rows:?}");
    }
}

#[test]
fn widget_waits_for_fence_and_preserves_interaction_across_reflow() {
    let (mut stream, inbox, errors) = MdStream::new();
    let registry = Registry::new();
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    stream.feed("До\n```vex\ncard id=card title=\"Длинный заголовок карточки\"\ncheckbox id=check label=Флаг checked=false\n``").unwrap();
    inbox.drain(&mut app, 0, &registry);
    assert_eq!(app.elements.len(), 2);
    std::thread::spawn(move || {
        stream.feed("`\nПосле").unwrap();
        stream.finish().unwrap();
    })
    .join()
    .unwrap();
    assert_eq!(app.elements.len(), 2);
    inbox.drain(&mut app, 0, &registry);
    assert_eq!(errors.try_iter().count(), 0);
    let card = app.find_id("card").unwrap();
    let check = app.find_id("check").unwrap();
    let after = *app.elements[0].children.last().unwrap();
    let wide = frame(&app, 44, 30);
    let rect = wide.rect_of(check).unwrap();
    dispatch(Event::Click { x: rect.x, y: rect.y }, &mut app, &wide);
    let narrow = frame(&app, 14, 30);
    for renderer in [&wide, &narrow] {
        let widget = renderer.rect_of(card).unwrap();
        assert_eq!(renderer.rect_of(after).unwrap().y, widget.y + widget.h);
    }
    assert!(narrow.rect_of(after).unwrap().y > wide.rect_of(after).unwrap().y);
    let rows = screen_rows(&narrow, 14);
    assert!(rows.iter().any(|s| s.contains("[x] Флаг")));
    assert!(rows.iter().any(|s| s.contains("После")));
}

#[test]
fn errors_are_addressable_and_do_not_leave_partial_widgets() {
    let (mut stream, inbox, errors) = MdStream::new();
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    stream.feed("До\n\n```vex\ncard id=lost title=A\nunknown\nbar label=b\n```\nПосле\n```vex\ntext id=bad \"x\"").unwrap();
    stream.finish().unwrap();
    inbox.drain(&mut app, 0, &Registry::new());
    assert!(app.find_id("lost").is_none() && app.find_id("bad").is_none());
    let lines: Vec<Vec<_>> =
        errors.try_iter().map(|group| group.iter().map(|e| e.line).collect()).collect();
    assert_eq!(lines, [vec![5, 6], vec![9]]);
    for id in ["@md.0.3", "@md.0.9"] {
        let index = app.find_id(id).unwrap();
        assert!(app.elements[index].style.color == Color::Named(NamedColor::Muted));
    }
    let rows = screen_rows(&frame(&app, 65, 15), 65);
    for expected in ["Строка 5", "Строка 6", "После", "Строка 9"] {
        assert!(rows.iter().any(|row| row.contains(expected)), "{rows:?}");
    }
}

#[test]
fn scrolling_selection_and_inline_attributes_share_character_offsets() {
    let mut app = message(["мы **шли  ~~домой~~**\n\n`*код*` [тут](url)"]);
    let mut renderer = frame(&app, 5, 4);
    dispatch(Event::Scroll { x: 0, y: 0, delta: 1 }, &mut app, &renderer);
    renderer.draw_frame(&app, 5, 4);
    dispatch(Event::MouseDown { x: 0, y: 1 }, &mut app, &renderer);
    dispatch(Event::MouseDrag { x: 3, y: 1 }, &mut app, &renderer);
    assert_eq!(app.sel_range(1), Some((8, 11)));
    renderer.draw_frame(&app, 5, 4);
    let cells = &renderer.prepared_frame().cells;
    assert!(cells[5].ch == 'д' && cells[5].bold && cells[5].strike);
    assert!(cells[7].bg == Some(app.theme.selection_bg));
    assert!(cells[8].bg != Some(app.theme.selection_bg));
    let wide = frame(&app, 32, 10);
    let text = rich(&app, 2);
    assert_eq!(text.text, "*код* тут");
    assert!(wide.prepared_frame().cells[64].fg == Color::Named(NamedColor::BrightYellow));
    assert!(wide.prepared_frame().cells[70].underline);
}

#[test]
fn palette_changes_recolor_existing_headings_and_cards() {
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    let (mut stream, inbox, _) = MdStream::new();
    for color in [NamedColor::BrightCyan, NamedColor::Outline] {
        app.theme.palette.insert(color, Color::Named(NamedColor::Green));
    }
    stream.feed("# Тема\n```vex\ncard id=c title=A\n```").unwrap();
    stream.finish().unwrap();
    inbox.drain(&mut app, 0, &Registry::new());
    let renderer = frame(&app, 25, 10);
    let top = renderer.rect_of(app.find_id("c").unwrap()).unwrap().y;
    for index in [0, usize::from(top) * 25] {
        let Color::Named(color) = renderer.prepared_frame().cells[index].fg else { panic!() };
        assert!(app.theme.color(color) == Color::Named(NamedColor::Green));
        assert!(Theme::default().color(color) != Color::Named(NamedColor::Green));
    }
}

#[test]
fn streamed_checkboxes_keep_their_own_click_targets() {
    let source = "- [ ] Первый\n- [x] Второй";
    let mut app = message(source.chars().map(|ch| ch.to_string()));
    let renderer = frame(&app, 20, 4);
    dispatch(Event::Click { x: 1, y: 0 }, &mut app, &renderer);
    dispatch(Event::Click { x: 1, y: 1 }, &mut app, &renderer);
    let rows = screen_rows(&frame(&app, 20, 4), 20);
    assert_eq!(rows[0].trim(), "[x] Первый");
    assert_eq!(rows[1].trim(), "[ ] Второй");
}

#[test]
fn nested_styles_and_escaped_markers_survive_fragmentation() {
    let source = r"***оба*** \*знак\* ~~_да_~~ snake_case";
    let app = message(source.chars().map(|ch| ch.to_string()));
    let text = rich(&app, 1);
    assert_eq!(text.text, "оба *знак* да snake_case");
    assert_eq!(text.spans.len(), 2);
    assert!(text.spans[0].style.bold() && text.spans[0].style.italic());
    assert!(text.spans[1].strike && text.spans[1].style.italic());
}

#[test]
fn syntax_colors_follow_character_positions_during_streaming() {
    let (mut stream, inbox, _) = MdStream::new();
    let mut app = AppState::new();
    let registry = Registry::new();
    stream.feed("```ru").unwrap();
    stream.feed("st\nlet имя = \"текст //").unwrap();
    inbox.drain(&mut app, 0, &registry);
    let preview = frame(&app, 50, 5);
    assert!(preview.prepared_frame().cells[0].bold);
    assert!(preview.prepared_frame().cells[18].fg == Color::Named(NamedColor::BrightGreen));

    stream.feed(" внутри\"; // снаружи\n/* let\n42 */\nlet n = 42;\n```").unwrap();
    stream.finish().unwrap();
    inbox.drain(&mut app, 0, &registry);
    assert_eq!(app.elements.len(), 2);
    let text = &rich(&app, 1).text;
    assert_eq!(text, "let имя = \"текст // внутри\"; // снаружи\n/* let\n42 */\nlet n = 42;");
    let rendered = frame(&app, 50, 5);
    let cells = &rendered.prepared_frame().cells;
    assert!(cells[0].fg == Color::Named(NamedColor::BrightMagenta));
    assert!(cells[18].fg == Color::Named(NamedColor::BrightGreen));
    for index in [29, 53, 100] {
        assert!(cells[index].italic && cells[index].fg == Color::Named(NamedColor::BrightBlack));
    }
    assert!(cells[158].fg == Color::Named(NamedColor::BrightYellow));
}

#[test]
fn code_fences_use_their_language_and_leave_unknown_code_literal() {
    use NamedColor::*;
    for (tag, source, color) in [
        ("rs", "fn main() {}", BrightMagenta),
        ("Python", "def size():", BrightMagenta),
        ("py", "# текст", BrightBlack),
        ("javascript", "function draw() {}", BrightMagenta),
        ("js", "`текст`", BrightGreen),
        ("ts", "interface Message {}", BrightMagenta),
        ("json", "\"русский ключ\": 2", Cyan),
        ("bash", "echo \"hello\"", BrightMagenta),
        ("sh", "$example", Cyan),
        ("text", "**сырой текст**", BrightWhite),
        ("", "let a = 3", BrightWhite),
    ] {
        let markdown = format!("```{tag}\n{source}\n```");
        let app = message(markdown.chars().map(|c| c.to_string()));
        assert_eq!(rich(&app, 1).text, source);
        assert!(frame(&app, 40, 2).prepared_frame().cells[0].fg == Color::Named(color), "{tag}");
    }
}
