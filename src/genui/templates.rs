use std::rc::Rc;

use crate::app::AppState;
use crate::element::{Element, ElementCode, ElementData, FocusMode, InputExpansion};
use crate::events::Event;
use crate::style::{Align, Border, NamedColor, Style, TextStyle};

use super::component::{Component, ComponentData, GenEvent};
use super::mount::BuildContext;

const BAR_W: usize = 30;

pub fn card(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Card { title } = &component.data else {
        return Err("card: внутренняя ошибка шаблона".into());
    };
    g.app.push_child(Element::container_rounded(&g.id_for(""), card_style(g.app)));
    let index = g.app.cursor;
    g.app.push_child(Element::label(&g.id_for("title"), title, heading_style(g.app)));
    // подсветка рамки карточки: hover по детям всплывает до контейнера
    g.app.elements[index].code = Some(ElementCode {
        on_focus: Some(Box::new(set_border(true))),
        on_unfocus: Some(Box::new(set_border(false))),
        ..Default::default()
    });
    Ok(())
}

pub fn text(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Text { text } = &component.data else {
        return Err("text: внутренняя ошибка шаблона".into());
    };
    g.app.push_child(Element::text(&g.id_for(""), text, Style::default()));
    Ok(())
}

pub fn stat(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Stat { title, value } = &component.data else {
        return Err("stat: внутренняя ошибка шаблона".into());
    };
    g.app.push_child(Element::label(&g.id_for(""), title, muted_style(g.app)));
    g.app.push_sibling(Element::text(&g.id_for("value"), value, heading_style(g.app)));
    Ok(())
}

pub fn bar(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Bar { label, value, max } = &component.data else {
        return Err("bar: внутренняя ошибка шаблона".into());
    };
    let filled = if *max == 0 { 0 } else { *value as usize * BAR_W / *max as usize };
    let line = format!("{label} {} {}", "█".repeat(filled.min(BAR_W)), "░".repeat(BAR_W - filled.min(BAR_W)));
    g.app.push_child(Element::text(&g.id_for(""), &line, Style::default()));
    Ok(())
}

pub fn button(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Button { label, action } = &component.data else {
        return Err("button: внутренняя ошибка шаблона".into());
    };
    let id = g.id_for("");
    let action = action.clone();
    let handler = g.on_event.as_ref().cloned();
    g.app.push_child(Element::button(&id, label, button_style(g.app)));
    let index = g.app.cursor;
    g.app.elements[index].code = Some(ElementCode {
        on_click: Some(Box::new(move |_, app| {
            if let Some(handler) = &handler {
                handler(app, GenEvent { id: id.clone(), action: action.clone(), value: None });
            }
            true
        })),
        ..Default::default()
    });
    Ok(())
}

pub fn checkbox(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Checkbox { label, checked } = &component.data else {
        return Err("checkbox: внутренняя ошибка шаблона".into());
    };
    let handler = g.on_event.as_ref().cloned();
    let element = checkbox_element(g.id_for(""), label, *checked, g.app.elements.len(), move |app, event| {
        if let Some(handler) = &handler {
            handler(app, event);
        }
    });
    g.app.push_child(element);
    Ok(())
}

fn checkbox_element(
    id: String,
    label: &str,
    checked: bool,
    index: usize,
    notify: impl Fn(&mut AppState, GenEvent) + 'static,
) -> Element {
    let mark = if checked { "[x]" } else { "[ ]" };
    // label не выделяется мышью, но кликабелен: focus_mode вручную
    let mut el = Element::label(&id, &format!("{mark} {label}"), Style::default());
    el.focus_mode = FocusMode::Click;
    let label = label.to_owned();
    el.code = Some(ElementCode {
        on_click: Some(Box::new(move |_, app: &mut AppState| {
            let ElementData::LabelData(text) = &mut app.elements[index].data else {
                return true;
            };
            let now = !text.starts_with("[x]");
            let mark = if now { "[x]" } else { "[ ]" };
            *text = format!("{mark} {label}");
            app.dirty = true;
            notify(app, GenEvent {
                id: id.clone(),
                action: "toggle".into(),
                value: Some(now.to_string()),
            });
            true
        })),
        ..Default::default()
    });
    el
}

pub fn input(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Input { placeholder } = &component.data else {
        return Err("input: внутренняя ошибка шаблона".into());
    };
    let id = g.id_for("");
    let handler = g.on_event.as_ref().cloned();
    let index = g.app.elements.len();
    let mut input = Element::input(
        &id,
        placeholder,
        InputExpansion::None,
        Style { height: Some(1), margin: 1, ..Default::default() },
    );
    let code = input.code.as_mut().expect("input installs keyboard handlers");
    let edit = code.on_key.take().expect("input installs on_key");
    code.on_key = Some(Box::new(move |event, app| {
        if index != app.focused {
            return false;
        }
        if event != Event::Enter {
            return edit(event, app);
        }
        let Some(ElementData::InputData { value, .. }) = app.elements.get(index).map(|el| &el.data) else {
            return false;
        };
        if let Some(handler) = &handler {
            handler(app, GenEvent {
                id: id.clone(),
                action: "submit".into(),
                value: Some(value.clone()),
            });
        }
        true
    }));
    g.app.push_child(input);
    Ok(())
}

pub fn pair(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Pair { label, value, total } = &component.data else {
        return Err("pair: внутренняя ошибка шаблона".into());
    };
    let style = if *total { heading_style(g.app) } else { Style::default() };
    g.app.push_child(Element::pair(&g.id_for(""), label, value, style));
    Ok(())
}

pub fn divider(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    if !matches!(component.data, ComponentData::Divider) {
        return Err("divider: внутренняя ошибка шаблона".into());
    }
    g.app.push_child(Element::label(&g.id_for(""), "", Style {
        height: Some(1),
        border: Some(Border { width: 1, color: g.app.theme.color(NamedColor::BrightBlack) }),
        ..Default::default()
    }));
    Ok(())
}

pub fn badge(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Badge { label } = &component.data else {
        return Err("badge: внутренняя ошибка шаблона".into());
    };
    let width = label.chars().count().saturating_add(2).min(usize::from(u16::MAX)) as u16;
    g.app.push_child(Element::label(&g.id_for(""), &format!(" {label} "), Style {
        width: Some(width),
        height: Some(1),
        background: Some(g.app.theme.color(NamedColor::BrightBlack)),
        color: g.app.theme.color(NamedColor::BrightWhite),
        ..Default::default()
    }));
    Ok(())
}

pub fn todo(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Todo { items } = &component.data else {
        return Err("todo: внутренняя ошибка шаблона".into());
    };
    g.app.push_child(Element::container(&g.id_for(""), Style::default()));
    let done = items.iter().filter(|(_, checked)| *checked).count();
    g.app.push_child(Element::pair(
        &g.id_for("progress"), "Готово", &format!("{done} из {}", items.len()), muted_style(g.app),
    ));
    let progress = g.app.cursor;
    let start = g.app.elements.len();
    let end = start + items.len();
    for (offset, (label, checked)) in items.iter().enumerate() {
        let id = g.id_for(&format!("item{}", offset + 1));
        let handler = g.on_event.as_ref().cloned();
        let element = checkbox_element(id, label, *checked, start + offset, move |app, event| {
            let done = app.elements[start..end].iter().filter(|el| {
                matches!(&el.data, ElementData::LabelData(text) if text.starts_with("[x]"))
            }).count();
            if let ElementData::PairData { value, .. } = &mut app.elements[progress].data {
                *value = format!("{done} из {}", end - start);
            }
            if let Some(handler) = &handler {
                handler(app, event);
            }
        });
        g.app.push_sibling(element);
    }
    Ok(())
}

pub fn diagram(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Diagram { stages } = &component.data else {
        return Err("diagram: внутренняя ошибка шаблона".into());
    };
    g.app.push_child(Element::container(&g.id_for(""), Style { margin: 1, ..Default::default() }));
    let root = g.app.cursor;
    let node_width = stages.iter().filter(|stage| stage.len() == 1)
        .map(|stage| stage[0].chars().count().saturating_add(4))
        .max().unwrap_or(0).min(usize::from(u16::MAX)) as u16;
    for (row, stage) in stages.iter().enumerate() {
        g.app.cursor = root;
        if row > 0 {
            let id = g.id_for(&format!("arrow{row}"));
            let arrow = Element::label(&id, "↓", Style {
                width: Some(1), height: Some(1), align: Align::Center,
                color: g.app.theme.color(NamedColor::Cyan), ..Default::default()
            });
            g.app.push_child(arrow);
            g.app.cursor = root;
        }
        let parallel = stage.len() > 1;
        if parallel {
            let columns = u16::try_from(stage.len()).unwrap_or(u16::MAX);
            g.app.push_child(Element::grid(&g.id_for(&format!("stage{row}")), columns, 8, Style::default()));
        }
        let parent = g.app.cursor;
        for (column, label) in stage.iter().enumerate() {
            g.app.cursor = parent;
            let id = g.id_for(&format!("node{row}-{column}"));
            let mut style = choice_style(g.app);
            if !parallel {
                style.width = Some(node_width);
                style.align = Align::Center;
            }
            if row + 1 == stages.len() {
                style.background = Some(g.app.theme.color(NamedColor::BrightBlack));
                style.color = g.app.theme.color(NamedColor::BrightWhite);
            }
            g.app.push_child(Element::label(&id, &format!(" {label} "), style));
        }
    }
    Ok(())
}

pub fn quiz(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let ComponentData::Quiz { question, options, correct, explanation } = &component.data else {
        return Err("quiz: внутренняя ошибка шаблона".into());
    };
    let correct = *correct;
    let explanation = explanation.as_deref().map(Rc::<str>::from);
    g.app.push_child(Element::container(&g.id_for(""), Style::default()));
    g.app.push_child(Element::label(&g.id_for("question"), question, Style {
        margin: 1,
        ..heading_style(g.app)
    }));
    let first = g.app.elements.len();
    let feedback = first + options.len();
    for (number, label) in options.iter().enumerate() {
        let explanation = explanation.clone();
        let id = g.id_for(&format!("option{}", number + 1));
        let mut option = Element::pair(&id, &format!(" {label}"), "", choice_style(g.app));
        option.focus_mode = FocusMode::Click;
        option.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                let passed = number == correct;
                let accent = if passed { NamedColor::BrightGreen } else { NamedColor::BrightRed };
                let color = app.theme.color(accent);
                for index in first..feedback {
                    let selected = index == first + number;
                    let style = choice_style(app);
                    let element = &mut app.elements[index];
                    element.style = style;
                    if let ElementData::PairData { value, .. } = &mut element.data {
                        value.clear();
                        if selected {
                            value.push_str(if passed { "Верно " } else { "Ошибка " });
                        }
                    }
                    if selected {
                        element.style.color = color;
                        if let Some(border) = &mut element.style.border {
                            border.color = color;
                        }
                    }
                }
                let message = match (passed, explanation.as_deref()) {
                    (true, Some(text)) => format!("Верно. {text}"),
                    (true, None) => "Верно.".into(),
                    (false, _) => "Неверно. Попробуйте ещё раз.".into(),
                };
                let element = &mut app.elements[feedback];
                element.data = ElementData::LabelData(message);
                element.style.color = color;
                app.dirty = true;
                true
            })),
            ..Default::default()
        });
        g.app.push_sibling(option);
    }
    g.app.push_sibling(Element::label(&g.id_for("feedback"), "Выберите один ответ.", Style {
        margin: 1,
        ..muted_style(g.app)
    }));
    Ok(())
}

fn choice_style(app: &AppState) -> Style {
    Style {
        border: Some(Border { width: 1, color: app.theme.color(NamedColor::BrightBlack) }),
        ..Default::default()
    }
}

fn card_style(app: &AppState) -> Style {
    Style {
        padding: 1,
        margin: 1,
        border: Some(Border { width: 1, color: app.theme.color(NamedColor::BrightBlack) }),
        ..Default::default()
    }
}

fn heading_style(app: &AppState) -> Style {
    Style {
        text_style: TextStyle::Bold,
        color: app.theme.color(NamedColor::White),
        ..Default::default()
    }
}

fn muted_style(app: &AppState) -> Style {
    Style {
        color: app.theme.color(NamedColor::BrightBlack),
        ..Default::default()
    }
}

fn button_style(app: &AppState) -> Style {
    Style {
        background: Some(app.theme.color(NamedColor::Blue)),
        color: app.theme.color(NamedColor::Black),
        margin: 1,
        ..Default::default()
    }
}

fn set_border(on: bool) -> impl Fn(&mut AppState, usize) -> bool {
    move |app, index| {
        if let Some(border) = &mut app.elements[index].style.border {
            border.color = app.theme.color(if on { NamedColor::White } else { NamedColor::BrightBlack });
        }
        true
    }
}
