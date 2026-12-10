use std::time::Duration;
use crossterm::event::{self, Event as CTEvent, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, MouseButton};

use crate::{AppState, Event};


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
            MouseEventKind::Up(MouseButton::Left) => {
                Some(Event::Click { x: m.column, y: m.row })
            }
            MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                Some(Event::MouseMove { x: m.column, y: m.row })
            }
            _ => None, // Down/Drag/Moved/Scroll затычка
        },
        _ => None, // Focus/Resize/Paste затычка
    }
}

//диспетчер: берёт событие и решает, какому элементу его отдать
pub fn dispatch(event: Event, app: &mut AppState, r: &crate::render::Renderer) {
    app.dirty = true;
    match event {
        // событие идет в focus el
        Event::Key(_) | Event::Enter | Event::Tab | Event::Escape | Event::Backspace | Event::Up | Event::Down => {
            let target = app.focused;
            call_on_key(app, target, event);
        }
        // найти элемент клика, сфокусировать, вызвать on_click
        Event::Click { x, y } => {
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
                call_on_click(app, target, event);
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
