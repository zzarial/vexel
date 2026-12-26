use std::{cell::RefCell, rc::Rc};

use vexel::events::dispatch;
use vexel::genui::{BuildContext, Component, ComponentData, GenEvent, Registry, mount};
use vexel::render::Renderer;
use vexel::{AppState, Element, ElementData, Event, Style};

#[test]
fn cards_group_records_until_the_next_card_or_blank_line() {
    let mut app = AppState::new();
    mount(&mut app, 0, concat!(
        "::vexel\ncard title=\"Бюджет\"\ntext \"внутри\"\n",
        "bar label=Грамматика value=400 max=1000\nstat title=Всего value=\"3 200\"\n",
        "card id=second title=B\n\ntext id=outside \"вне карточки\"\n::end",
    )).unwrap();

    let first = app.find_id("@1").unwrap();
    let second = app.find_id("second").unwrap();
    let outside = app.find_id("outside").unwrap();
    assert_eq!(app.elements[0].children, [first, second, outside]);
    assert_eq!(app.elements[first].children.len(), 5);
    let bar = &app.elements[app.find_id("@3").unwrap()];
    assert!(matches!(&bar.data, ElementData::TextData(text) if text.matches('█').count() == 12));
}

#[test]
fn diagnostics_keep_lines_from_parsing_and_building() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\nwidget foo=1\nbar value=400 max=1000\n",
        "bar label=x value=abc max=10\nbutton label=ок\ntext \"a\" junk=2\n::end",
    )).unwrap_err();

    assert_eq!(errors.len(), 5);
    for (i, expected) in ["неизвестный шаблон", "нет ключа label", "не число", "нет ключа action", "неизвестный ключ"].iter().enumerate() {
        assert_eq!(errors[i].line, i + 2);
        assert!(errors[i].message.contains(expected), "{:?}", errors[i]);
    }
    assert_eq!(app.elements.len(), 1);
}

#[test]
fn completed_blocks_close_cards_and_skip_surrounding_text() {
    let mut app = AppState::new();
    mount(&mut app, 0, concat!(
        "Пояснение до блока\n::vexel\ncard id=first title=A\ntext \"внутри\"\n::end\n",
        "Пояснение между блоками\n::vexel\ntext id=outside \"вне\"\n::end",
    )).unwrap();
    assert_eq!(app.elements.len(), 5);
    assert_eq!(app.elements[app.find_id("outside").unwrap()].parent, 0);
}

#[test]
fn missing_end_leaves_the_target_untouched() {
    let mut app = AppState::new();
    app.push_child(Element::container("host", Style::default()));
    let parent = app.cursor;
    app.dirty = false;

    let errors = mount(&mut app, parent, "::vexel\ncard title=A\ntext id=lost \"часть\"").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 1);
    assert!(errors[0].message.contains("нет ::end"));
    assert!(app.elements[parent].children.is_empty());
    assert_eq!(app.cursor, parent);
    assert_eq!(app.elements.len(), 2);
    assert!(!app.dirty);

    mount(&mut app, parent, "::vexel\ntext id=ready \"Готово\"\n::end").unwrap();
    assert_eq!(app.elements[app.find_id("ready").unwrap()].parent, parent);
    assert!(app.dirty);
}

#[test]
fn unfinished_block_does_not_discard_previously_completed_blocks() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\ntext id=kept \"готово\"\n::end\n",
        "::vexel\ntext id=lost \"оборвалось\"",
    )).unwrap_err();

    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 4);
    assert!(app.find_id("kept").is_some());
    assert!(app.find_id("lost").is_none());
}

#[test]
fn a_new_block_does_not_complete_a_previous_unclosed_block() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\ntext id=lost \"оборвалось\"\n",
        "::vexel\ntext id=kept \"готово\"\n::end",
    )).unwrap_err();

    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 1);
    assert!(app.find_id("lost").is_none());
    assert!(app.find_id("kept").is_some());
}

#[test]
fn auto_ids_are_reserved_and_unique_across_mounts() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, "::vexel\ntext \"без id\"\ntext \"второй\" id=@1\n::end").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 3);
    mount(&mut app, 0, "::vexel\ntext \"следующий\"\n::end").unwrap();
    assert_eq!(app.find_id("@1"), Some(1));
    assert_eq!(app.find_id("@2"), Some(2));
}

#[test]
fn explicit_id_rejects_reserved_occupied_and_invalid_values() {
    let mut app = AppState::new();
    app.push_child(Element::label("manual", "До", Style::default()));
    for id in ["root", "manual", "", "a.value", "0first"] {
        let errors = mount(&mut app, 0, &format!("::vexel\ntext id={id} \"x\"\n::end")).unwrap_err();
        assert_eq!(errors.len(), 1, "{id:?}: {errors:?}");
        assert_eq!(app.elements.len(), 2);
    }
}

#[test]
fn repeated_id_keeps_the_first_record() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, "::vexel\ntext id=dup \"первый\"\ntext id=dup \"второй\"\n::end").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 3);
    assert_eq!(app.elements.len(), 2);
    assert!(matches!(&app.elements[1].data, ElementData::TextData(text) if text == "первый"));

    app.dirty = false;
    assert!(mount(&mut app, 0, "::vexel\ntext id=dup \"третий\"\n::end").is_err());
    assert!(!app.dirty);
}

#[test]
fn duplicate_id_key_and_unused_position_are_rejected() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\nbar label=x value=1 max=2 id=a id=b\n",
        "text \"потеряно\" text=\"явный\"\n::end",
    )).unwrap_err();
    assert_eq!(errors.len(), 2);
    assert!(errors[0].message.contains("дважды"));
    assert!(errors[1].message.contains("лишнее"));
    assert_eq!(app.elements.len(), 1);
}

fn failing_builder(context: &mut BuildContext<'_>, _: &Component) -> Result<(), String> {
    context.app.push_child(Element::container(&context.id_for(""), Style::default()));
    context.app.push_child(Element::label(&context.id_for("inner"), "Внутри", Style::default()));
    context.app.push_sibling(Element::label(&context.id_for("next"), "Сосед", Style::default()));
    Err("сборка оборвалась".into())
}

#[test]
fn builder_rollback_restores_cursor_prev_and_child_links() {
    let mut app = AppState::new();
    let mut registry = Registry::new();
    registry.insert("broken", failing_builder);
    let errors = registry.mount(&mut app, 0, "::vexel\ncard id=first title=A\nbroken id=lost\n::end").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 3);
    assert_eq!(app.elements.len(), 3);
    assert_eq!(app.elements[1].children, [2]);
    assert_eq!((app.cursor, app.prev), (2, 1));
    app.back_cursor();
    assert_eq!(app.cursor, 1);
    assert!(app.find_id("lost").is_none());
}

#[test]
fn failed_container_keeps_previous_card_open_for_the_next_record() {
    let mut app = AppState::new();
    let mut registry = Registry::new();
    registry.insert_container("broken", failing_builder);
    let errors = registry.mount(&mut app, 0, concat!(
        "::vexel\ncard id=first title=A\nbroken id=lost\ntext id=child \"после\"\n::end",
    )).unwrap_err();
    assert_eq!(errors.len(), 1);
    let first = app.find_id("first").unwrap();
    assert_eq!(app.elements[app.find_id("child").unwrap()].parent, first);
    assert_eq!(app.elements[0].children, [first]);
}

#[test]
fn empty_builder_is_reported_and_next_record_is_mounted() {
    let mut app = AppState::new();
    let mut registry = Registry::new();
    registry.insert("empty", |_, _| Ok(()));
    let errors = registry.mount(&mut app, 0, concat!(
        "::vexel\ncard id=first title=A\nempty id=lost\n\ntext id=kept \"после\"\n::end",
    )).unwrap_err();

    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 3);
    assert!(errors[0].message.contains("ни одного элемента"));
    assert!(app.find_id("lost").is_none());
    assert_eq!(app.elements[app.find_id("kept").unwrap()].parent, 0);
}

#[test]
fn registry_builds_a_custom_template() {
    let mut app = AppState::new();
    let mut registry = Registry::new();
    registry.insert("notice", |g, c| {
        let ComponentData::Custom { primary: Some(text), .. } = &c.data else {
            return Err("notice: ожидаю текст".into());
        };
        g.app.push_child(Element::label(&g.id_for(""), text, Style::default()));
        Ok(())
    });
    registry.mount(&mut app, 0, "::vexel\nnotice id=custom \"Свой шаблон\"\n::end").unwrap();
    let index = app.find_id("custom").unwrap();
    assert!(matches!(&app.elements[index].data, ElementData::LabelData(text) if text == "Свой шаблон"));
}

fn capturing_registry() -> (Registry, Rc<RefCell<Vec<GenEvent>>>) {
    let mut registry = Registry::new();
    let events = Rc::new(RefCell::new(Vec::new()));
    let received = events.clone();
    registry.on_event(move |_, event| received.borrow_mut().push(event));
    (registry, events)
}

fn click(app: &mut AppState, id: &str) {
    let index = app.find_id(id).unwrap();
    let click = app.elements[index].code.as_mut().unwrap().on_click.take().unwrap();
    click(Event::Click { x: 0, y: 0 }, app);
}

#[test]
fn button_calls_the_host_after_the_registry_is_dropped() {
    let mut app = AppState::new();
    let (registry, events) = capturing_registry();
    registry.mount(&mut app, 0, "::vexel\nbutton id=act action=refresh label=Обновить\n::end").unwrap();
    drop(registry);
    click(&mut app, "act");

    let events = events.borrow();
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].id.as_str(), events[0].action.as_str()), ("act", "refresh"));
}

#[test]
fn checkbox_toggles_locally_and_notifies_the_host() {
    let mut app = AppState::new();
    let (registry, events) = capturing_registry();
    registry.mount(&mut app, 0, "::vexel\ncheckbox id=check label=Тема checked=false\n::end").unwrap();
    click(&mut app, "check");

    let index = app.find_id("check").unwrap();
    assert!(matches!(&app.elements[index].data, ElementData::LabelData(text) if text == "[x] Тема"));
    assert_eq!(events.borrow()[0].value.as_deref(), Some("true"));
}

#[test]
fn button_is_safe_without_a_host_handler() {
    let mut app = AppState::new();
    mount(&mut app, 0, "::vexel\nbutton id=act action=go label=Пуск\n::end").unwrap();
    click(&mut app, "act");
    assert_eq!(app.elements.len(), 2);
}

#[test]
fn input_edits_and_submits_only_when_focused() {
    let mut app = AppState::new();
    let (registry, events) = capturing_registry();
    registry.mount(&mut app, 0, concat!(
        "::vexel\ninput id=first placeholder=Первый\ninput id=second placeholder=Второй\n::end",
    )).unwrap();
    let first = app.find_id("first").unwrap();
    let second = app.find_id("second").unwrap();
    let renderer = Renderer::new();
    dispatch(Event::Enter, &mut app, &renderer);
    dispatch(Event::Key('x'), &mut app, &renderer);
    assert_eq!(app.focused, 0);
    assert!(events.borrow().is_empty());

    app.focused = second;
    dispatch(Event::Key('я'), &mut app, &renderer);
    dispatch(Event::Left, &mut app, &renderer);
    dispatch(Event::Key('а'), &mut app, &renderer);
    assert!(events.borrow().is_empty());
    dispatch(Event::Enter, &mut app, &renderer);
    let events = events.borrow();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!((event.id.as_str(), event.action.as_str(), event.value.as_deref()), ("second", "submit", Some("ая")));
    assert_eq!(app.focused, second);
    assert!(matches!(&app.elements[first].data, ElementData::InputData { value, caret: 0, .. } if value.is_empty()));
}

#[test]
fn malformed_composition_records_do_not_add_elements() {
    let mut app = AppState::new();
    let errors = mount(&mut app, 0, concat!(
        "::vexel\npair label=\"Деталь\"\ndivider style=green\nbadge label=\"\"\n",
        "quiz question=Вопрос options=\"А||Б\" correct=1\n",
        "quiz question=Вопрос options=\"А|Б\" correct=3\n",
        "todo items=\"Сборка||Тесты\"\ntodo items=\"Сборка|Тесты\" checked=3\n",
        "diagram steps=\"Вход|Парсер;|Выход\"\n::end",
    )).unwrap_err();

    assert_eq!(app.elements.len(), 1);
    assert_eq!(errors.len(), 8);
    for (index, name) in ["pair", "divider", "badge", "quiz", "quiz", "todo.items", "todo.checked", "diagram.steps"].iter().enumerate() {
        assert_eq!(errors[index].line, index + 2);
        assert!(errors[index].message.starts_with(name), "{:?}", errors[index]);
    }
}
