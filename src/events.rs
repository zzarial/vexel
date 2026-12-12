use std::time::Duration;
use crossterm::event::{self, Event as CTEvent, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, MouseButton};

use crate::{AppState, Event, Element, ElementData};
use crate::layout::content_inset;


pub fn poll_event(timeout: Duration) -> bool {
    event::poll(timeout).unwrap_or(false)
}
//переводит crossterm event type в lib/Event
pub fn read_event() -> Option<Event> {
    match event::read().ok()? {
        // --- клавиатура ---
        // kitty protocol шлёт Press/Repeat/Release: без фильтра символ вводится дважды
        CTEvent::Key(key) if key.kind == KeyEventKind::Press => match key.code {
            // Ctrl/Alt — не текст (Ctrl+C не должен печатать 'c').
            // SHIFT не исключаем: с ним приходят заглавные буквы и символы
            KeyCode::Char(c) if !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => Some(Event::Key(c)),
            KeyCode::Enter => Some(Event::Enter),
            KeyCode::Tab => Some(Event::Tab),
            KeyCode::Esc => Some(Event::Escape),
            KeyCode::Backspace => Some(Event::Backspace),
            KeyCode::Up => Some(Event::Up),
            KeyCode::Down => Some(Event::Down),
            _ => None,
        },
        // --- мышь ---
        CTEvent::Mouse(m) => match m.kind {
            MouseEventKind::Down(MouseButton::Left) => Some(Event::MouseDown { x: m.column, y: m.row }),
            MouseEventKind::Drag(MouseButton::Left) => Some(Event::MouseDrag { x: m.column, y: m.row }),
            MouseEventKind::Up(MouseButton::Left) => Some(Event::MouseUp { x: m.column, y: m.row }),
            MouseEventKind::Moved => Some(Event::MouseMove { x: m.column, y: m.row }),
            _ => None, // Scroll и правая кнопка — затычка
        },
        _ => None, // Focus/Resize/Paste затычка
    }
}

//диспетчер: берёт событие и решает, какому элементу его отдать
pub fn dispatch(event: Event, app: &mut AppState, r: &crate::render::Renderer) {
    app.dirty = true;
    // Esc снимает выделение (и всё равно идёт в on_key фокуса)
    if let Event::Escape = event {
        app.anchor = None;
        app.head = None;
    }
    match event {
        // событие идет в focus el
        Event::Key(_) | Event::Enter | Event::Tab | Event::Escape | Event::Backspace | Event::Up | Event::Down => {
            let target = app.focused;
            call_on_key(app, target, event);
        }
        // совместимость: кто-то может прислать Click руками
        Event::Click { x, y } => do_click(app, r, x, y, Event::Click { x, y }),
        // ── выделение и клик ──
        // зажали кнопку: якорь (если элемент выделяемый)
        Event::MouseDown { x, y } => {
            app.anchor = None;
            app.head = None;
            let Some(target) = r.hit_test(x, y) else { return };
            if !is_selectable(app, target) { return; }
            let pos = pos_in_element(app, r, target, x, y);
            app.anchor = Some((target, pos));
            app.head = Some((target, pos));
        }
        // тянем: едет только голова, якорь стоит на месте
        Event::MouseDrag { x, y } => {
            let Some((el, _)) = app.anchor else { return };
            let Some(target) = r.hit_test(x, y) else { return };
            if target != el { return; } // выделение живёт внутри одного элемента
            let pos = pos_in_element(app, r, target, x, y);
            app.head = Some((el, pos));
        }
        // отпустили: что-то выделили -> копируем; нет -> это был клик
        Event::MouseUp { x, y } => {
            let selection = match (app.anchor, app.head) {
                (Some((ea, a)), Some((eh, b))) if ea == eh && a != b => Some((ea, a.min(b), b.max(a))),
                _ => None,
            };
            match selection {
                Some((el, start, end)) => {
                    let Some(text) = el_text(&app.elements[el]) else { return };
                    let copied: String = text.chars()
                        .skip(start as usize)
                        .take((end - start) as usize)
                        .collect();
                    copy_to_clipboard(&copied);
                    // sel не сбрасываем: подсветка остаётся до Esc или следующего MouseDown
                }
                None => {
                    app.anchor = None;
                    app.head = None;
                    do_click(app, r, x, y, Event::Click { x, y });
                }
            }
        }
        Event::MouseMove { x, y } => {
            if let Some(target) = r.hit_test(x, y) {
                if app.focused != target {
                    let old = app.focused;
                    call_on_unfocus(app, old);
                    bubble_unfocus(app, old);

                    call_on_focus(app, target);
                    bubble_focus(app, target);
                    app.focused = target;
                }
            }
        }
    }
}

// ── выделение текста ──

// бывшая ветка Click: hit_test, оверлей, смена фокуса, on_click
fn do_click(app: &mut AppState, r: &crate::render::Renderer, x: u16, y: u16, cb_event: Event) {
    let target = r.hit_test(x, y);

    if let Some(overlay) = app.overlay {
        let inside = match target {
            Some(t) => is_inside(app, t, overlay),
            None => false,
        };
        if !inside {
            close_overlay(app);
            return;
        }
    }

    if let Some(target) = target {
        if app.focused != target {
            let old = app.focused;
            call_on_unfocus(app, old);
            bubble_unfocus(app, old);

            call_on_focus(app, target);
            bubble_focus(app, target);
            app.focused = target;
        }
        call_on_click(app, target, cb_event);
    }
}

// выделяемое: системный текст (TextData) и юзерский ввод (InputData).
// рамки/кнопки/контейнеры — нет
fn is_selectable(app: &AppState, index: usize) -> bool {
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
fn pos_in_element(app: &AppState, r: &crate::render::Renderer, target: usize, x: u16, y: u16) -> u16 {
    let Some(rect) = r.rect_of(target) else { return 0 };
    let el = &app.elements[target];
    let inset = content_inset(el);
    let col = x.saturating_sub(rect.x.saturating_add(inset)); // букв от левого края текста
    let row = y.saturating_sub(rect.y.saturating_add(inset)); // номер строки от верха текста
    let line_len = rect.w.saturating_sub(inset * 2) as usize; // букв в одной строке
    let len = el_text(el).map_or(0, |t| t.chars().count());
    (row as usize * line_len + col as usize).min(len) as u16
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

fn take_focus(app: &mut AppState, target: usize) -> Option<Box<dyn Fn(&mut AppState, usize)>> {
    app.elements.get_mut(target)?.code.as_mut()?.on_focus.take()
}
fn take_unfocus(app: &mut AppState, target: usize) -> Option<Box<dyn Fn(&mut AppState, usize)>> {
    app.elements.get_mut(target)?.code.as_mut()?.on_unfocus.take()
}

// целевой элемент лежит внутри поддерева ancestor?
fn is_inside(app: &AppState, mut current: usize, ancestor: usize) -> bool {
    loop {
        if current == ancestor { return true; }
        let parent = app.elements[current].parent;
        if parent == current { return false; } // дошли до root — клик был мимо
        current = parent;
    }
}

// скрыть поддерево целиком (delete_element = visible=false)
fn hide_subtree(app: &mut AppState, index: usize) {
    let children = app.elements[index].children.clone();
    app.delete_element(index);
    for child in children {
        hide_subtree(app, child);
    }
}

// закрыть модалку: спрятать поддерево, снять фокус, сбросить overlay.
// публичная: её зовут и клик снаружи, и кнопки закрытия пользователя
pub fn close_overlay(app: &mut AppState) {
    let Some(overlay) = app.overlay else { return };
    app.dirty = true; // экран точно меняется: поддерево скрывается
    let old = app.focused;
    call_on_unfocus(app, old);
    bubble_unfocus(app, old);
    hide_subtree(app, overlay);
    app.focused = 0;
    app.overlay = None;
}

// ── тик: покадровые таймеры ──

// главный цикл зовёт каждый кадр. on_tick вызывается у ВСЕХ элементов,
// включая скрытые: таймер модалки должен уметь сбрасываться, пока она закрыта
pub fn tick(app: &mut AppState) {
    let len = app.elements.len();
    for index in 0..len {
        let Some(cb) = take_tick(app, index) else { continue };
        cb(app, index);
        // колбэк мог удалить элемент -> put через get_mut, не индексация
        if let Some(code) = app.elements.get_mut(index).and_then(|e| e.code.as_mut()) {
            code.on_tick = Some(cb);
        }
    }
}

fn take_tick(app: &mut AppState, target: usize) -> Option<Box<dyn Fn(&mut AppState, usize)>> {
    app.elements.get_mut(target)?.code.as_mut()?.on_tick.take()
}

// колбэк лежит внутри app, а вызывать его надо С app -> take на время вызова
fn take_key(app: &mut AppState, target: usize) -> Option<Box<dyn Fn(Event, &mut AppState)>> {
    app.elements.get_mut(target)?.code.as_mut()?.on_key.take()
}
fn take_click(app: &mut AppState, target: usize) -> Option<Box<dyn Fn(Event, &mut AppState)>> {
    app.elements.get_mut(target)?.code.as_mut()?.on_click.take()
}

fn call_on_key(app: &mut AppState, target: usize, event: Event) {
    let Some(cb) = take_key(app, target) else { return };
    cb(event, app);
    // колбэк мог удалить элемент -> put через get_mut, не индексация
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_key = Some(cb);
    }
}

fn call_on_click(app: &mut AppState, target: usize, event: Event) {
    let Some(cb) = take_click(app, target) else { return };
    cb(event, app);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_click = Some(cb);
    }
}

fn call_on_focus(app: &mut AppState, target: usize) {
    let Some(cb) = take_focus(app, target) else { return };
    cb(app, target);
    // возвращаем коллбек на место
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_focus = Some(cb);
    }
}

fn call_on_unfocus(app: &mut AppState, target: usize) {
    let Some(cb) = take_unfocus(app, target) else { return };
    cb(app, target);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_unfocus = Some(cb);
    }
}

// всплытие: поднимаемся по parent и вызываем on_focus у каждого предка
fn bubble_focus(app: &mut AppState, target: usize) {
    let mut current = target;
    loop {
        let parent = app.elements[current].parent;
        if parent == current { break; } // дошли до root
        call_on_focus(app, parent);
        current = parent;
    }
}

fn bubble_unfocus(app: &mut AppState, target: usize) {
    let mut current = target;
    loop {
        let parent = app.elements[current].parent;
        if parent == current { break; }
        call_on_unfocus(app, parent);
        current = parent;
    }
}
