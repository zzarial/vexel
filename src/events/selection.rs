use crate::app::AppState;
use crate::element::{Element, ElementData};
use crate::layout::content_inset;
use crate::render::Renderer;
use super::Event;

// ── выделение текста ──

// текст выделения (уже с обрезанным хвостом) или None:
// нет выделения / пустое / одни пробелы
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

// выделяемое: системный текст (TextData) и юзерский ввод (InputData).
// рамки/кнопки/контейнеры — нет
pub(crate) fn is_selectable(app: &AppState, index: usize) -> bool {
    matches!(&app.elements[index].data, ElementData::TextData(_) | ElementData::InputData { .. })
}

// текст, который выделяется: строка у текста, value (или placeholder) у инпута
fn el_text(el: &Element) -> Option<&str> {
    match &el.data {
        ElementData::TextData(t) => Some(t),
        ElementData::InputData { value, placeholder, .. } => {
            Some(if value.is_empty() { placeholder } else { value })
        }
        _ => None,
    }
}

// (x, y) мыши -> номер символа в тексте элемента.
// pos = row * line_len + col, потом clamp на длину текста
pub(crate) fn pos_in_element(app: &AppState, r: &Renderer, target: usize, x: u16, y: u16) -> u16 {
    let Some(rect) = r.rect_of(target) else { return 0 };
    let el = &app.elements[target];
    let inset = content_inset(el);
    let col = x.saturating_sub(rect.x.saturating_add(inset)); // букв от левого края текста
    let row = y.saturating_sub(rect.y.saturating_add(inset)); // номер строки от верха текста
    let line_len = rect.w.saturating_sub(inset * 2) as usize; // букв в одной строке
    let len = el.data.selectable_len(); // хвостовые пробелы мышь «не видит»
    (row as usize * line_len + col as usize).min(len) as u16
}

// Shift+Left/Right: клавиатурное выделение. Выделение живёт в
// AppState (anchor/head), поэтому им управляет dispatch, а не элемент.
// 1) выделения не было — anchor сажается в каретку фокусного инпута
// 2) head едет на один символ с clamp в [0, selectable_len]
// 3) каретка элемента, где сидит head, следует за ним
pub(crate) fn shift_move(app: &mut AppState, event: Event) {
    let step: i16 = if matches!(event, Event::ShiftLeft) { -1 } else { 1 };
    if app.head.is_none() {
        let ElementData::InputData { caret, .. } = &app.elements[app.focused].data
            else { return }; // фокус не в инпуте — выделение не с чего начинать
        app.anchor = Some((app.focused, *caret as u16));
        app.head = Some((app.focused, *caret as u16));
    }
    let Some((el, pos)) = app.head else { return };
    let limit = app.elements[el].data.selectable_len() as i16;
    let new_pos = (pos as i16 + step).clamp(0, limit) as u16;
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

// ── буфер обмена через OSC 52 ──
// escape-последовательность: терминал сам кладёт текст в клипборд (работает и по ssh)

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

// положить текст в системный клипборд (если терминал поддерживает OSC 52)
pub fn copy_to_clipboard(text: &str) {
    use std::io::Write;
    let seq = format!("\x1b]52;c;{}\x1b\\", b64(text.as_bytes()));
    let mut out = std::io::stdout();
    let _ = out.write_all(seq.as_bytes());
    let _ = out.flush();
}
