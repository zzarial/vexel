use crate::app::AppState;
use crate::element::{Element, ElementData};
use crate::layout::{content_inset, inner_width};
use crate::render::Renderer;
use crate::style::Position;
use crate::text::{caret_cell, caret_pos, caret_step, col_of};
use super::callbacks::call_on_change;
use super::Event;

struct Selection<'a> {
    elements: &'a [usize],
    start: usize,
    end: usize,
}

impl<'a> Selection<'a> {
    fn from_app(app: &'a AppState) -> Option<Self> {
        let (anchor, start) = app.anchor?;
        let (head, end) = app.head?;
        let element = app.elements.get(anchor)?;
        if anchor == head {
            return Some(Self {
                elements: std::slice::from_ref(&element.index),
                start: usize::from(start.min(end)),
                end: usize::from(start.max(end)),
            });
        }
        if !same_selection_group(app, anchor, head) { return None; }

        let siblings = &app.elements.get(element.parent)?.children;
        let first = siblings.iter().position(|&index| index == anchor)?;
        let last = siblings.iter().position(|&index| index == head)?;
        let (first, last, start, end) = if first <= last {
            (first, last, start, end)
        } else {
            (last, first, end, start)
        };
        Some(Self {
            elements: &siblings[first..=last],
            start: usize::from(start),
            end: usize::from(end),
        })
    }

    fn range(&self, app: &AppState, index: usize) -> Option<(usize, usize)> {
        let first = self.elements[0];
        if first != index && !same_selection_group(app, first, index) { return None; }
        let len = app.elements[index].data.selectable_len();
        let start = if first == index { self.start.min(len) } else { 0 };
        let end = if self.elements.last() == Some(&index) { self.end.min(len) } else { len };
        Some((start, end))
    }
}

impl AppState {
    pub fn sel_range(&self, index: usize) -> Option<(usize, usize)> {
        let selection = Selection::from_app(self)?;
        if !selection.elements.contains(&index) { return None; }
        selection.range(self, index)
    }
}

pub(crate) fn same_selection_group(app: &AppState, first: usize, second: usize) -> bool {
    let (Some(first), Some(second)) = (app.elements.get(first), app.elements.get(second)) else {
        return false;
    };
    !first.class.is_empty()
        && first.class == second.class
        && first.parent == second.parent
        && [first, second].into_iter().all(|element| {
            element.style.visible
                && element.style.position == Position::Relative
                && element.data.flowing_text().is_some()
        })
}

pub(crate) fn selection_text(app: &AppState) -> Option<String> {
    let selection = Selection::from_app(app)?;
    let parts: Vec<String> = selection.elements.iter().filter_map(|&index| {
        let (start, end) = selection.range(app, index)?;
        let text = el_text(&app.elements[index])?;
        Some(text.chars().skip(start).take(end - start).collect())
    }).collect();
    let copied = parts.join("\n");
    let trimmed = copied.trim_end();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

pub(crate) fn is_selectable(app: &AppState, index: usize) -> bool {
    let data = &app.elements[index].data;
    data.flowing_text().is_some() || matches!(data, ElementData::InputData { value, .. } if !value.is_empty())
}

fn el_text(el: &Element) -> Option<&str> {
    match &el.data {
        ElementData::InputData { value, .. } => Some(value),
        data => data.flowing_text(),
    }
}

pub(crate) fn pos_in_element(app: &AppState, r: &Renderer, target: usize, x: u16, y: u16) -> u16 {
    let Some(rect) = r.geometry_of(target) else { return 0 };
    let el = &app.elements[target];
    let inset = content_inset(el);
    let col = x.saturating_sub(rect.x.saturating_add(inset));
    let row = (i64::from(y) - rect.y - i64::from(inset)).max(0) as usize;
    let line_len = rect.w.saturating_sub(inset.saturating_mul(2)) as usize;
    let len = el.data.selectable_len();
    if matches!(&el.data, ElementData::InputData { value, .. } if value.is_empty()) {
        return 0;
    }
    let pos = if matches!(el.data, ElementData::InputData { .. }) {
        // инпут: жёсткая сетка, как у draw_input
        let text = el_text(el).unwrap_or("");
        let lines: Vec<_> = crate::text::hard_rows(text, line_len).collect();
        let row = row.min(lines.len().saturating_sub(1));
        caret_pos(&lines, row, usize::from(col)).min(len)
    } else if let Some(text) = el.data.flowing_text() {
        crate::text::rows(text, line_len).nth(row).map_or(len, |line| line.position(col.into()))
    } else {
        len
    };
    pos.min(usize::from(u16::MAX)) as u16
}

pub(crate) fn shift_move(app: &mut AppState, event: Event) {
    let ElementData::InputData { caret, value, .. } = &app.elements[app.focused].data else { return };
    if value.is_empty() { return; }
    if app.head.is_none() {
        app.anchor = Some((app.focused, *caret as u16));
        app.head = Some((app.focused, *caret as u16));
    }
    let Some((el, pos)) = app.head else { return };
    let limit = app.elements[el].data.selectable_len();
    let new_pos = match event {
        Event::ShiftLeft => pos.saturating_sub(1),
        Event::ShiftRight => ((pos as usize + 1).min(limit)) as u16,
        Event::ShiftUp | Event::ShiftDown => {
            let l = inner_width(app, el);
            if let Some(text) = app.elements[el].data.flowing_text() {
                let lines: Vec<_> = crate::text::rows(text, l).collect();
                let row = lines.partition_point(|line| line.start <= usize::from(pos)) - 1;
                let column = col_of(lines[row].text, usize::from(pos) - lines[row].start);
                let next = if event == Event::ShiftUp { row.saturating_sub(1) } else { (row + 1).min(lines.len() - 1) };
                lines[next].position(column).min(usize::from(u16::MAX)) as u16
            } else if let Some(text) = el_text(&app.elements[el]) {
                // инпут: жёсткая сетка; на крайних рядах выделение тянется к краю текста
                let lines: Vec<_> = crate::text::hard_rows(text, l).collect();
                let (row, column) = caret_cell(&lines, usize::from(pos));
                let new_pos = if event == Event::ShiftUp {
                    if row == 0 { 0 } else { caret_step(&lines, row - 1, column) }
                } else if row + 1 >= lines.len() {
                    limit // последний ряд: caret_step уехал бы назад по той же строке
                } else {
                    caret_step(&lines, row + 1, column)
                };
                new_pos.min(usize::from(u16::MAX)) as u16
            } else if event == Event::ShiftUp {
                pos.saturating_sub(l as u16)
            } else {
                ((pos as usize + l).min(limit)) as u16
            }
        }, 
        Event::ShiftHome => 0,
        Event::ShiftEnd => el_text(&app.elements[el]).map_or(0, |t| t.chars().count()) as u16,
        _ => return,
    };
    app.head = Some((el, new_pos));
    if let ElementData::InputData { caret, .. } = &mut app.elements[el].data {
        *caret = new_pos as usize;
    }
}

pub(crate) fn copy_selection(app: &mut AppState) {
    if let Some(text) = selection_text(app) {
        copy_to_clipboard(&text);
    }
}

pub fn delete_selection(app: &mut AppState) -> bool {
    let Some((el, a)) = app.anchor else { return false };
    let Some((eh, b)) = app.head else { return false };
    if el != eh || a == b { return false }
    if !matches!(&app.elements[el].data, ElementData::InputData { .. }) { return false }
    let (start, end) = (a.min(b) as usize, a.max(b) as usize);
    let mut deleted = false;
    if let ElementData::InputData { value, caret, .. } = &mut app.elements[el].data {
        let mut chars: Vec<char> = value.chars().collect();
        let end = end.min(chars.len());
        let start = start.min(end);
        chars.drain(start..end);
        *value = chars.into_iter().collect();
        *caret = start;
        deleted = true;
    }
    app.anchor = None;
    app.head = None;
    if deleted {
        let value = match &app.elements[el].data {
            ElementData::InputData { value, .. } => value.clone(),
            _ => String::new(),
        };
        call_on_change(app, el, value);
    }
    deleted
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn b64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn copy_to_clipboard(text: &str) {
    use std::io::Write;
    let seq = format!("\x1b]52;c;{}\x1b\\", b64(text.as_bytes()));
    let mut out = std::io::stdout();
    let _ = out.write_all(seq.as_bytes());
    let _ = out.flush();
}

