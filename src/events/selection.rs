use crate::app::AppState;
use crate::element::{Element, ElementData};
use crate::layout::{content_inset, inner_width};
use crate::render::Renderer;
use super::Event;

// текст выделения
pub(crate) fn selection_text(app: &AppState) -> Option<String> {
    let (ea, a) = app.anchor?;
    let (eh, b) = app.head?;
    if ea != eh || a == b { return None; }
    let text = el_text(&app.elements[ea])?;
    let copied: String = text.chars()
        .skip(a.min(b) as usize)
        .take((b.max(a) - a.min(b)) as usize)
        .collect::<String>()
        .trim_end()
        .to_string();
    if copied.is_empty() { None } else { Some(copied) }
}

pub(crate) fn is_selectable(app: &AppState, index: usize) -> bool {
    matches!(&app.elements[index].data, ElementData::TextData(_) | ElementData::InputData { .. })
}

fn el_text(el: &Element) -> Option<&str> {
    match &el.data {
        ElementData::TextData(t) => Some(t),
        ElementData::InputData { value, placeholder, .. } => {
            Some(if value.is_empty() { placeholder } else { value })
        }
        _ => None,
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
    (row * line_len + col as usize).min(len).min(usize::from(u16::MAX)) as u16
}

pub(crate) fn shift_move(app: &mut AppState, event: Event) {
    if app.head.is_none() {
        let ElementData::InputData { caret, .. } = &app.elements[app.focused].data
            else { return }; // фокус не в инпуте — выделение не с чего начинать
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
            match event {
                Event::ShiftUp => pos.saturating_sub(l as u16),
                _ => ((pos as usize + l).min(limit)) as u16,
            }
        }
        _ => return,
    };
    app.head = Some((el, new_pos));
    if let ElementData::InputData { caret, .. } = &mut app.elements[el].data {
        *caret = new_pos as usize;
    }
}

// Ctrl+C: копировать текущее выделение (как MouseUp, но без клика)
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
    if let ElementData::InputData { value, caret, .. } = &mut app.elements[el].data {
        let mut chars: Vec<char> = value.chars().collect();
        let end = end.min(chars.len());
        let start = start.min(end);
        chars.drain(start..end);
        *value = chars.into_iter().collect();
        *caret = start;
    }
    app.anchor = None;
    app.head = None;
    true
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64(data: &[u8]) -> String {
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

// положить текст в буфер
pub fn copy_to_clipboard(text: &str) {
    use std::io::Write;
    let seq = format!("\x1b]52;c;{}\x1b\\", b64(text.as_bytes()));
    let mut out = std::io::stdout();
    let _ = out.write_all(seq.as_bytes());
    let _ = out.flush();
}

