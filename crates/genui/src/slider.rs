use std::{cell::Cell, rc::Rc};

use vexel::{AppState, Color, Element, ElementCode, Event, FocusMode, NamedColor, Style, render};

use super::{BuildContext, Component, GenEvent, panels::fields};

pub(super) fn build(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [label, min, max, value] = fields(component, ["label", "min", "max", "value"])?;
    let parse = |text: &str| {
        text.parse::<i32>()
            .map(i64::from)
            .map_err(|_| format!("slider: ожидаю целое число, получено {text:?}"))
    };
    let (min, max, value) = (parse(min)?, parse(max)?, parse(value)?);
    if min >= max || !(min..=max).contains(&value) {
        return Err("slider: ожидаю min < max и value в заданном диапазоне".into());
    }

    let id = g.id_for("");
    let index = g.app.elements.len();
    let state = Rc::new(Cell::new(value));
    let handler = g.on_event.clone();
    let change = {
        let id = id.clone();
        let state = state.clone();
        Rc::new(move |app: &mut AppState, value: i64| {
            let value = value.clamp(min, max);
            if state.replace(value) != value {
                app.dirty = true;
                if let Some(handler) = &handler {
                    handler(
                        app,
                        GenEvent {
                            id: id.clone(),
                            action: "change".into(),
                            value: Some(value.to_string()),
                        },
                    );
                }
            }
        })
    };

    let label = label.to_owned();
    let read_value = state.clone();
    let mut element = Element::canvas(
        &id,
        Style {
            height: Some(2),
            ..Default::default()
        },
        move |w, h, put| {
            let value = read_value.get();
            let text = value.to_string();
            let right = w.saturating_sub(text.len() as u16);
            write(&label, 0, right.saturating_sub(1), put);
            write(&text, right, w, put);
            if h < 2 {
                return;
            }
            let width = i64::from(w - 1);
            let thumb = ((value - min) * width + (max - min) / 2) / (max - min);
            for x in 0..w {
                let x_value = i64::from(x);
                let ch = if x_value == thumb { '●' } else { '━' };
                let color = if x_value <= thumb {
                    NamedColor::Accent
                } else {
                    NamedColor::Muted
                };
                put(
                    x,
                    1,
                    render::Cell {
                        ch,
                        fg: Color::Named(color),
                        ..Default::default()
                    },
                );
            }
        },
    );
    element.focus_mode = FocusMode::Click;
    element.code = Some(ElementCode {
        on_key: Some(Box::new({
            let change = change.clone();
            move |event, app| {
                if app.focused != index {
                    return false;
                }
                let value = match event {
                    Event::Left => state.get() - 1,
                    Event::Right => state.get() + 1,
                    Event::Home => min,
                    Event::End => max,
                    _ => return false,
                };
                change(app, value);
                true
            }
        })),
        on_pointer: Some(Rc::new(move |event, app, rect| {
            let x = match event {
                Event::Click { x, .. } | Event::MouseDrag { x, .. } => x,
                _ => return,
            };
            let span = i64::from(rect.w.saturating_sub(1));
            if span == 0 {
                return;
            }
            let x = i64::from(x.saturating_sub(rect.x)).min(span);
            change(app, min + (x * (max - min) + span / 2) / span);
        })),
        ..Default::default()
    });
    g.app.push_child(element);
    Ok(())
}

fn write(text: &str, x: u16, width: u16, put: &mut dyn FnMut(u16, u16, render::Cell)) {
    let mut col = usize::from(x);
    for ch in text.chars() {
        let step = vexel::str_width(ch.encode_utf8(&mut [0; 4]));
        if col + step > usize::from(width) {
            break;
        }
        if step == 0 {
            continue;
        }
        put(
            col as u16,
            0,
            render::Cell {
                ch,
                fg: Color::Named(NamedColor::Text),
                ..Default::default()
            },
        );
        col += step;
    }
}
