use std::{cell::Cell, rc::Rc};

use vexel::genui::{BuildContext, Component, ComponentData, Registry};
use vexel::{
    AppState, Border, Color, Element, ElementCode, ElementData, FocusMode, NamedColor, Style,
    TextStyle,
};

pub(super) fn register(registry: &mut Registry) {
    registry.insert("notice", notice);
    registry.insert("details", details);
    registry.insert("faq", faq);
    registry.insert("tabs", tabs);
}

fn notice(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [kind, title, text] = fields(component, ["kind", "title", "text"])?;
    let (mark, color) = match kind {
        "ok" => ("+", NamedColor::BrightGreen),
        "warn" => ("!", NamedColor::BrightYellow),
        "error" => ("×", NamedColor::BrightRed),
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
        .push_sibling(Element::label(&g.id_for("body"), text, Style::default()));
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
            color: Color::Named(NamedColor::Cyan),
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
    let [labels, pages] = fields(component, ["labels", "pages"])?;
    let labels: Vec<_> = labels.split('|').map(str::trim).collect();
    let pages: Vec<_> = pages.split('|').map(str::trim).collect();
    if !(2..=4).contains(&labels.len())
        || labels.len() != pages.len()
        || labels.iter().chain(&pages).any(|item| item.is_empty())
    {
        return Err("tabs: нужны 2–4 непустые пары подписей и страниц через |".into());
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
        labels.len() as u16,
        6,
        Style::default(),
    ));
    let tab_row = g.app.cursor;
    let first = g.app.elements.len();
    let body = g.id_for("body");
    let active = Rc::new(Cell::new(0));
    for (index, (label, page)) in labels.into_iter().zip(&pages).enumerate() {
        let active = Rc::clone(&active);
        let body = body.clone();
        let page = (*page).to_owned();
        let mut tab = Element::button(
            &g.id_for(&format!("tab{}", index + 1)),
            label,
            tab_style(index == 0),
        );
        tab.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                let before = active.replace(index);
                if before != index {
                    app.elements[first + before].style = tab_style(false);
                    app.elements[first + index].style = tab_style(true);
                    app.set_text(&body, &page);
                    app.dirty = true;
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
    Ok(())
}

fn tab_style(active: bool) -> Style {
    Style {
        height: Some(1),
        background: active.then_some(Color::Named(NamedColor::BrightBlack)),
        text_style: if active {
            TextStyle::BoldUnderline
        } else {
            TextStyle::Normal
        },
        ..Default::default()
    }
}

fn fields<'a, const N: usize>(
    component: &'a Component,
    names: [&str; N],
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
    if let Some(i) = values.iter().position(|value| value.is_empty()) {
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
        let mut registry = Registry::new();
        register(&mut registry);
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
