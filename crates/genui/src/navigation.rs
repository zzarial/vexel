use std::{collections::BTreeMap, rc::Rc};

use vexel::{
    AppState, CaretMode, Color, Element, ElementCode, ElementData, Event, FocusMode,
    InputExpansion, NamedColor, Style,
};

use super::{
    BuildContext, Component, EventHandler, GenEvent, panels::fields_with_optional,
    templates::body_style,
};

#[derive(Default)]
struct Branch(BTreeMap<String, Branch>);

pub(super) fn tree(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [paths, expanded] = fields_with_optional(component, ["paths", "expanded"], 1)?;
    let expanded = match expanded {
        "false" | "" => false,
        "true" => true,
        _ => return Err("tree.expanded: ожидаю true или false".into()),
    };
    let mut tree = Branch::default();
    for path in paths.split('|').map(str::trim) {
        let mut node = &mut tree;
        for (depth, part) in path.split('/').enumerate() {
            if depth >= 32 || part.trim().is_empty() || matches!(part, "." | "..") {
                return Err(
                    "tree.paths: ожидаю относительные пути с непустыми частями, до 32 уровней"
                        .into(),
                );
            }
            node = node.0.entry(part.to_owned()).or_default();
        }
    }
    g.app
        .push_child(Element::container(&g.id_for(""), body_style()));
    let root = g.app.cursor;
    let mut next = 0;
    push_branches(g, root, "", tree, expanded, &mut next);
    Ok(())
}

fn push_branches(
    g: &mut BuildContext<'_>,
    parent: usize,
    prefix: &str,
    tree: Branch,
    expanded: bool,
    next: &mut usize,
) {
    for (name, branch) in tree.0 {
        g.app.cursor = parent;
        *next += 1;
        let id = g.id_for(&format!("node{next}"));
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if branch.0.is_empty() {
            let handler = g.on_event.clone();
            let root = g.id_for("");
            let mut leaf = Element::label(&id, &format!("  {name}"), body_style());
            leaf.focus_mode = FocusMode::Click;
            leaf.code = Some(ElementCode {
                on_click: Some(Box::new(move |_, app| {
                    send(&handler, &root, path.clone(), app)
                })),
                ..Default::default()
            });
            g.app.push_child(leaf);
            continue;
        }
        g.app.push_child(Element::container(&id, body_style()));
        let header = g.app.elements.len();
        let branch_title = |expanded| if expanded { '▾' } else { '▸' };
        let mut label = Element::label(
            &format!("{id}.label"),
            &format!("{} {name}", branch_title(expanded)),
            Style {
                color: Color::Named(NamedColor::Accent),
                ..body_style()
            },
        );
        label.focus_mode = FocusMode::Click;
        label.code = Some(ElementCode {
            on_click: Some(Box::new(move |_, app| {
                let children = &mut app.elements[header + 1];
                children.style.visible = !children.style.visible;
                let marker = branch_title(children.style.visible);
                if let ElementData::LabelData(label) = &mut app.elements[header].data {
                    *label = format!("{marker} {name}");
                }
                app.dirty = true;
                true
            })),
            ..Default::default()
        });
        g.app.push_child(label);
        g.app.push_sibling(Element::container(
            &format!("{id}.children"),
            Style {
                x: 2,
                visible: expanded,
                ..body_style()
            },
        ));
        push_branches(g, g.app.cursor, &path, branch, expanded, next);
    }
}

pub(super) fn filter_list(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [items, placeholder] = fields_with_optional(component, ["items", "placeholder"], 1)?;
    let items: Vec<_> = items.split('|').map(str::trim).collect();
    if items.iter().any(|item| item.is_empty()) || items.len() > usize::from(u16::MAX) {
        return Err("filter_list.items: ожидаю непустые пункты, разделённые |".into());
    }
    let terms: Vec<_> = items
        .iter()
        .map(|item| (item.to_string(), item.to_lowercase()))
        .collect();
    let placeholder = if placeholder.is_empty() {
        "Поиск…"
    } else {
        placeholder
    };
    let id = g.id_for("");
    g.app.push_child(Element::container(&id, body_style()));
    let input_index = g.app.elements.len();
    let list_index = input_index + 1;
    let empty_index = list_index + 1;
    let handler = g.on_event.clone();
    let select = Rc::new(move |app: &mut AppState, row| {
        let Some(value) = app.elements[list_index].data.list_item(row) else {
            return false;
        };
        send(&handler, &id, value.to_owned(), app)
    });
    let mut input = Element::input(
        &g.id_for("query"),
        placeholder,
        InputExpansion::None,
        Style {
            height: Some(1),
            background: Some(Color::Named(NamedColor::Surface)),
            ..body_style()
        },
    );
    if let ElementData::InputData { caret_mode, .. } = &mut input.data {
        *caret_mode = CaretMode::OnFocus;
    }
    let code = input.code.as_mut().unwrap();
    let edit = code.on_key.take().unwrap();
    code.on_key = Some(Box::new({
        let select = select.clone();
        move |event, app| {
            if app.focused != input_index {
                return false;
            }
            let list = &mut app.elements[list_index].data;
            match event {
                Event::Up => {
                    list.list_up();
                    true
                }
                Event::Down => {
                    list.list_down();
                    true
                }
                Event::Enter => {
                    let ElementData::ListData { selected, .. } = list else {
                        return false;
                    };
                    let row = *selected;
                    select(app, row)
                }
                event => edit(event, app),
            }
        }
    }));
    code.on_change = Some(Box::new(move |app, query| {
        let query = query.trim().to_lowercase();
        let matches: Vec<_> = terms
            .iter()
            .filter(|(_, term)| term.contains(&query))
            .map(|(label, _)| label.as_str())
            .collect();
        app.elements[list_index].data.list_replace(&matches);
        app.set_subtree_visible(empty_index, matches.is_empty());
        true
    }));
    g.app.push_child(input);
    let mut list = Element::list(&g.id_for("items"), &items, body_style());
    list.focus_mode = FocusMode::Click;
    let code = list.code.as_mut().unwrap();
    let list_key = code.on_key.take().unwrap();
    code.on_key = Some(Box::new(move |event, app| {
        app.focused == list_index && list_key(event, app)
    }));
    code.on_select = Some(Box::new(move |app, row| select(app, row)));
    g.app.push_sibling(list);
    g.app.push_sibling(Element::label(
        &g.id_for("empty"),
        "Совпадений нет",
        Style {
            color: Color::Named(NamedColor::Muted),
            visible: false,
            ..body_style()
        },
    ));
    Ok(())
}

fn send(handler: &Option<EventHandler>, id: &str, value: String, app: &mut AppState) -> bool {
    if let Some(handler) = handler {
        handler(
            app,
            GenEvent {
                id: id.to_owned(),
                action: "select".into(),
                value: Some(value),
            },
        );
    }
    true
}
