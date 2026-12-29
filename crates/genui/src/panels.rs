use std::{cell::Cell, rc::Rc};
use vexel::{
    AppState, Border, Color, Element, ElementCode, ElementData, FocusMode, NamedColor, Style,
    TextStyle,
};

use super::templates::{body_style, button_style};
use super::{BuildContext, Component, ComponentData, Registry};

pub(super) fn register(registry: &mut Registry) {
    registry.insert("notice", notice);
    registry.insert("details", details);
    registry.insert("faq", faq);
    registry.insert("tabs", tabs);
    registry.insert("choice", choice);
}

fn notice(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [kind, title, text] = fields(component, ["kind", "title", "text"])?;
    let (mark, color) = match kind {
        "ok" => ("+", NamedColor::Success),
        "warn" => ("!", NamedColor::Warning),
        "error" => ("×", NamedColor::Danger),
        _ => return Err("notice.kind: ожидаю ok, warn или error".into()),
    };
    let color = Color::Named(color);
    g.app.push_child(Element::container(
        &g.id_for(""),
        Style {
            border: Some(Border { width: 1, color }),
            ..Default::default()
        },
    ));
    g.app.push_child(Element::label(
        &g.id_for("title"),
        &format!("{mark} {title}"),
        Style {
            color,
            text_style: TextStyle::Bold,
            ..Default::default()
        },
    ));
    g.app
        .push_sibling(Element::label(&g.id_for("body"), text, body_style()));
    Ok(())
}

fn details(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [title, text] = fields(component, ["title", "text"])?;
    let id = g.id_for("");
    push_details(g.app, &id, title, text);
    Ok(())
}

fn faq(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [mode, questions, answers] = fields(component, ["mode", "questions", "answers"])?;
    let scroll = match mode {
        "scroll" => true,
        "expand" => false,
        _ => return Err("faq.mode: ожидаю scroll или expand".into()),
    };
    let questions: Vec<_> = questions.split('|').map(str::trim).collect();
    let answers: Vec<_> = answers.split('|').map(str::trim).collect();
    if questions.len() != answers.len()
        || questions.iter().chain(&answers).any(|item| item.is_empty())
    {
        return Err("faq: нужны непустые пары вопросов и ответов через |".into());
    }
    g.app.push_child(Element::container(
        &g.id_for(""),
        Style {
            height: scroll.then_some(6),
            ..Default::default()
        },
    ));
    let panel = g.app.cursor;
    if scroll {
        g.app.set_scrollable(panel, true);
    }
    for (index, (question, answer)) in questions.into_iter().zip(answers).enumerate() {
        g.app.cursor = panel;
        let id = g.id_for(&format!("item{}", index + 1));
        push_details(g.app, &id, question, answer);
    }
    Ok(())
}

fn push_details(app: &mut AppState, id: &str, title: &str, text: &str) {
    app.push_child(Element::container(
        id,
        Style {
            margin: 1,
            ..Default::default()
        },
    ));
    let header = app.elements.len();
    let mut element = Element::pair(
        &format!("{id}.title"),
        title,
        "+",
        Style {
            color: Color::Named(NamedColor::Accent),
            text_style: TextStyle::Bold,
            ..Default::default()
        },
    );
    element.focus_mode = FocusMode::Click;
    element.code = Some(ElementCode {
        on_click: Some(Box::new(move |_, app| {
            let body = header + 1;
            let open = !app.elements[body].style.visible;
            app.set_subtree_visible(body, open);
            if let ElementData::PairData { value, .. } = &mut app.elements[header].data {
                *value = if open { "-" } else { "+" }.into();
            }
            true
        })),
        ..Default::default()
    });
    app.push_child(element);
    app.push_sibling(Element::text(
        &format!("{id}.body"),
        text,
        Style {
            x: 1,
            visible: false,
            ..Default::default()
        },
    ));
}

fn tabs(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    pages(g, component, false)
}

fn choice(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    pages(g, component, true)
}

fn pages(g: &mut BuildContext<'_>, component: &Component, vertical: bool) -> Result<(), String> {
    let (labels, pages, copy) = if vertical {
        let [labels, pages] = fields(component, ["labels", "pages"])?;
        (labels, pages, false)
    } else {
        let [labels, pages, copy] =
            fields_with_optional(component, ["labels", "pages", "copy"], 2)?;
        let copy = match copy {
            "true" => true,
            "" | "false" => false,
            _ => return Err("tabs.copy: ожидаю true или false".into()),
        };
        (labels, pages, copy)
    };
    let labels: Vec<_> = labels.split('|').map(str::trim).collect();
    let pages: Vec<_> = pages.split('|').map(str::trim).collect();
    if !(2..=4).contains(&labels.len())
        || labels.len() != pages.len()
        || labels.iter().chain(&pages).any(|item| item.is_empty())
    {
        return Err("нужны 2–4 непустые пары подписей и страниц через |".into());
    }

    g.app.push_child(Element::container(
        &g.id_for(""),
        Style {
            margin: 1,
            ..Default::default()
        },
    ));
    g.app.push_child(Element::grid(
        &g.id_for("tabs"),
        if vertical { 1 } else { labels.len() as u16 },
        6,
        body_style(),
    ));
    let tab_row = g.app.cursor;
    let first = g.app.elements.len();
    let body = g.id_for("body");
    let active = Rc::new(Cell::new(0));
    let id = g.id_for("");
    let format_label = move |label: &str, checked: bool| {
        if vertical {
            format!("{} {label}", if checked { '●' } else { '○' })
        } else {
            label.to_owned()
        }
    };
    let labels: Rc<[_]> = labels.into_iter().map(str::to_owned).collect();
    for (index, (label, page)) in labels.iter().zip(&pages).enumerate() {
        let active = Rc::clone(&active);
        let body = body.clone();
        let page = (*page).to_owned();
        let labels = labels.clone();
        let handler = g.on_event.clone();
        let id = id.clone();
        let mut tab = Element::button(
            &g.id_for(&format!("tab{}", index + 1)),
            &format_label(label, index == 0),
            tab_style(index == 0),
        );
        tab.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                let before = active.replace(index);
                if before != index {
                    app.elements[first + before].style = tab_style(false);
                    app.elements[first + index].style = tab_style(true);
                    if vertical {
                        for (item, checked) in [(before, false), (index, true)] {
                            if let ElementData::ButtonData { label } =
                                &mut app.elements[first + item].data
                            {
                                *label = format_label(&labels[item], checked);
                            }
                        }
                    }
                    app.set_text(&body, &page);
                    app.dirty = true;
                    if let Some(handler) = &handler {
                        handler(
                            app,
                            super::GenEvent {
                                id: id.clone(),
                                action: "select".into(),
                                value: Some((index + 1).to_string()),
                            },
                        );
                    }
                }
                true
            })),
            ..Default::default()
        });
        g.app.cursor = tab_row;
        g.app.push_child(tab);
    }
    g.app.cursor = tab_row;
    g.app.push_sibling(Element::text(
        &body,
        pages[0],
        Style {
            margin: 1,
            ..Default::default()
        },
    ));
    if copy {
        let mut button = Element::button(
            &g.id_for("copy"),
            "Копировать",
            Style {
                height: Some(1),
                text_style: TextStyle::Bold,
                ..button_style()
            },
        );
        button.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                if let Some(index) = app.find_id(&body)
                    && let ElementData::TextData(text) = &app.elements[index].data
                {
                    vexel::events::copy_to_clipboard(text);
                }
                true
            })),
            ..Default::default()
        });
        g.app.push_sibling(button);
    }
    Ok(())
}

fn tab_style(active: bool) -> Style {
    Style {
        height: Some(1),
        background: active.then_some(Color::Named(NamedColor::Surface)),
        text_style: if active {
            TextStyle::BoldUnderline
        } else {
            TextStyle::Normal
        },
        ..body_style()
    }
}

pub(super) fn fields<'a, const N: usize>(
    component: &'a Component,
    names: [&str; N],
) -> Result<[&'a str; N], String> {
    fields_with_optional(component, names, N)
}

pub(super) fn fields_with_optional<'a, const N: usize>(
    component: &'a Component,
    names: [&str; N],
    required: usize,
) -> Result<[&'a str; N], String> {
    let ComponentData::Custom {
        name,
        primary: None,
        kv,
    } = &component.data
    else {
        return Err("ожидаю именованные параметры".into());
    };
    let mut values = [""; N];
    for (key, value) in kv {
        let Some(i) = names.iter().position(|&field| field == key) else {
            return Err(format!("{name}: неизвестный параметр {key}"));
        };
        if !values[i].is_empty() || value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(format!("{name}: неверный или повторный параметр {key}"));
        }
        values[i] = value.trim();
    }
    if let Some(i) = values[..required].iter().position(|value| value.is_empty()) {
        return Err(format!("{name}: нет параметра {}", names[i]));
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexel::{Event, layout::measure_tree};

    #[test]
    fn faq_mode_controls_whether_the_card_grows() {
        let registry = Registry::new();
        for mode in ["scroll", "expand"] {
            let mut app = AppState::new();
            app.set_scrollable(0, true);
            let source = format!(
                concat!(
                    "::vexel\ncard id=help title=Справка\n",
                    "faq id=faq mode={} questions=Вопрос answers=\"Пояснение к выбранному вопросу.\"\n",
                    "::end\n",
                ),
                mode
            );
            registry.mount(&mut app, 0, &source).unwrap();
            let card = app.find_id("help").unwrap();
            let before = measure_tree(&app, 30, 20)[card].h;
            let header = app.find_id("faq.item1.title").unwrap();
            let click = app.elements[header]
                .code
                .as_mut()
                .unwrap()
                .on_click
                .take()
                .unwrap();
            click(Event::Click { x: 0, y: 0 }, &mut app);
            let after = measure_tree(&app, 30, 20)[card].h;
            assert_eq!(after > before, mode == "expand");
            if mode == "scroll" {
                assert_eq!(after, before);
            }
        }
    }
}
