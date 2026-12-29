use std::{cell::Cell, rc::Rc};

use vexel::{
    Color, Element, ElementCode, FocusMode, NamedColor, RichText, Style, TextSpan, TextStyle,
};

use super::{
    BuildContext, Component, GenEvent,
    panels::{fields, fields_with_optional},
    templates::{body_style, button_style},
};

pub(super) fn confirm(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [title, text, yes, no] =
        fields_with_optional(component, ["title", "text", "yes", "no"], 2)?;
    let labels = [
        if yes.is_empty() {
            "Подтвердить"
        } else {
            yes
        },
        if no.is_empty() { "Отмена" } else { no },
    ];
    g.app
        .push_child(Element::container(&g.id_for(""), body_style()));
    g.app.push_child(Element::text(
        &g.id_for("title"),
        title,
        Style {
            text_style: TextStyle::Bold,
            ..body_style()
        },
    ));
    g.app
        .push_sibling(Element::text(&g.id_for("body"), text, body_style()));
    g.app
        .push_sibling(Element::grid(&g.id_for("actions"), 2, 12, body_style()));
    let actions = g.app.cursor;
    g.app.push_sibling(Element::text(
        &g.id_for("result"),
        "",
        Style {
            visible: false,
            ..body_style()
        },
    ));
    let result = g.app.cursor;
    let chosen = Rc::new(Cell::new(false));
    for (index, (action, label)) in ["confirm", "cancel"].into_iter().zip(labels).enumerate() {
        let choice = chosen.clone();
        let id = g.id_for("");
        let handler = g.on_event.clone();
        let mut button = Element::button(
            &g.id_for(action),
            label,
            Style {
                height: Some(1),
                background: Some(Color::Named(if index == 0 {
                    NamedColor::Accent
                } else {
                    NamedColor::Surface
                })),
                ..button_style()
            },
        );
        button.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                if choice.replace(true) {
                    return true;
                }
                app.set_subtree_visible(actions, false);
                app.set_subtree_visible(result, true);
                let status = if action == "confirm" {
                    "Подтверждено"
                } else {
                    "Отменено"
                };
                if let vexel::ElementData::TextData(text) = &mut app.elements[result].data {
                    *text = status.into();
                }
                if let Some(handler) = &handler {
                    handler(
                        app,
                        GenEvent {
                            id: id.clone(),
                            action: action.into(),
                            value: None,
                        },
                    );
                }
                true
            })),
            ..Default::default()
        });
        g.app.cursor = actions;
        g.app.push_child(button);
    }
    Ok(())
}

pub(super) fn timeline(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [events] = fields(component, ["events"])?;
    let mut output = RichText::default();
    let mut offset = 0;
    for entry in split_lines(events) {
        let mut fields = entry.splitn(3, ',').map(str::trim);
        let (Some(time), Some(status), Some(text)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err("timeline.events: ожидаю время,статус,описание".into());
        };
        if time.is_empty() || text.is_empty() {
            return Err("timeline.events: время и описание должны быть непустыми".into());
        }
        let (mark, color) = match status {
            "ok" => ('✓', NamedColor::Success),
            "run" => ('›', NamedColor::Accent),
            "wait" => ('·', NamedColor::Muted),
            "error" => ('×', NamedColor::Danger),
            _ => return Err("timeline.events: ожидаю ok, run, wait или error".into()),
        };
        if !output.text.is_empty() {
            output.text.push('\n');
            offset += 1;
        }
        let prefix = format!("{mark} {time}  ");
        let end = offset + prefix.chars().count();
        output.spans.push(span(offset..end, color, TextStyle::Bold));
        output.text.push_str(&prefix);
        output.text.push_str(text);
        offset = end + text.chars().count();
    }
    g.app
        .push_child(Element::rich_text(&g.id_for(""), output, body_style()));
    Ok(())
}

pub(super) fn diff(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [lines, path] = fields_with_optional(component, ["lines", "path"], 1)?;
    let lines = split_lines(lines);
    if lines
        .iter()
        .any(|line| !line.starts_with(['+', '-', '=', '@']))
    {
        return Err("diff.lines: каждая запись должна начинаться с +, -, = или @".into());
    }
    g.app
        .push_child(Element::container(&g.id_for(""), body_style()));
    let root = g.app.cursor;
    if !path.is_empty() {
        g.app.push_child(Element::text(
            &g.id_for("path"),
            path,
            Style {
                text_style: TextStyle::Bold,
                ..body_style()
            },
        ));
    }
    let mut visible_start = 0;
    let mut context_start = 0;
    while context_start < lines.len() {
        if !lines[context_start].starts_with('=') {
            context_start += 1;
            continue;
        }
        let end = context_start
            + lines[context_start..]
                .iter()
                .take_while(|line| line.starts_with('='))
                .count();
        if end - context_start > 4 {
            let (first, last) = (context_start + 2, end - 2);
            diff_part(
                g,
                root,
                &format!("shown{first}"),
                &lines[visible_start..first],
                true,
            );
            diff_toggle(g, root, first, last - first);
            diff_part(
                g,
                root,
                &format!("hidden{first}"),
                &lines[first..last],
                false,
            );
            visible_start = last;
        }
        context_start = end;
    }
    diff_part(g, root, "tail", &lines[visible_start..], true);
    Ok(())
}

fn diff_part(g: &mut BuildContext<'_>, root: usize, suffix: &str, lines: &[String], visible: bool) {
    let mut output = RichText::default();
    let mut offset = 0;
    for (i, line) in lines.iter().enumerate() {
        let color = match line.as_bytes()[0] {
            b'+' => NamedColor::Success,
            b'-' => NamedColor::Danger,
            b'@' => NamedColor::Accent,
            _ => NamedColor::Muted,
        };
        if i != 0 {
            output.text.push('\n');
            offset += 1;
        }
        if let Some(context) = line.strip_prefix('=') {
            output.text.push(' ');
            output.text.push_str(context);
        } else {
            output.text.push_str(line);
        }
        let end = offset + line.chars().count();
        output
            .spans
            .push(span(offset..end, color, TextStyle::Normal));
        offset = end;
    }
    g.app.cursor = root;
    g.app.push_child(Element::rich_text(
        &g.id_for(suffix),
        output,
        Style {
            visible,
            ..body_style()
        },
    ));
}

fn diff_toggle(g: &mut BuildContext<'_>, root: usize, first: usize, hidden: usize) {
    let header = g.app.elements.len();
    let collapsed = format!("▸ Показать контекст ({hidden})");
    let mut toggle = Element::label(
        &g.id_for(&format!("context{first}")),
        &collapsed,
        Style {
            color: Color::Named(NamedColor::Accent),
            ..body_style()
        },
    );
    toggle.focus_mode = FocusMode::Click;
    toggle.code = Some(ElementCode {
        on_click: Some(Box::new(move |_, app| {
            let open = !app.elements[header + 1].style.visible;
            app.set_subtree_visible(header + 1, open);
            if let vexel::ElementData::LabelData(label) = &mut app.elements[header].data {
                *label = if open {
                    "▾ Скрыть контекст".into()
                } else {
                    collapsed.clone()
                };
            }
            true
        })),
        ..Default::default()
    });
    g.app.cursor = root;
    g.app.push_child(toggle);
}

fn split_lines(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '|' => lines.push(String::new()),
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                lines.last_mut().unwrap().push('|');
            }
            other => lines.last_mut().unwrap().push(other),
        }
    }
    lines
}

fn span(range: std::ops::Range<usize>, color: NamedColor, style: TextStyle) -> TextSpan {
    TextSpan {
        range,
        style,
        color: Some(Color::Named(color)),
        background: None,
        strike: false,
    }
}
