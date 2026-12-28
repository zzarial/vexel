use crate::app::AppState;
use crate::element::{FocusCb, KeyCb};
use super::Event;

// take на время вызова кулбека
pub(crate) fn take_key(app: &mut AppState, target: usize) -> Option<KeyCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_key.take()
}
pub(crate) fn take_click(app: &mut AppState, target: usize) -> Option<KeyCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_click.take()
}
fn take_focus(app: &mut AppState, target: usize) -> Option<FocusCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_focus.take()
}
fn take_unfocus(app: &mut AppState, target: usize) -> Option<FocusCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_unfocus.take()
}
fn take_tick(app: &mut AppState, target: usize) -> Option<FocusCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_tick.take()
}

pub(crate) fn call_on_key(app: &mut AppState, target: usize, event: Event) -> bool {
    let Some(cb) = take_key(app, target) else { return false };
    let eaten = cb(event, app);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_key = Some(cb);
    }
    eaten
}

pub(crate) fn call_on_click(app: &mut AppState, target: usize, event: Event) {
    let Some(cb) = take_click(app, target) else { return };
    cb(event, app);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_click = Some(cb);
    }
}

pub(crate) fn call_on_select(app: &mut AppState, target: usize, selected: usize) -> bool {
    let Some(cb) = app.elements.get_mut(target)
        .and_then(|e| e.code.as_mut())
        .and_then(|code| code.on_select.take()) else { return false };
    let handled = cb(app, selected);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_select = Some(cb);
    }
    handled
}

pub(crate) fn call_on_change(app: &mut AppState, target: usize, value: String) {
    let Some(cb) = app.elements.get_mut(target)
        .and_then(|e| e.code.as_mut())
        .and_then(|c| c.on_change.take()) else { return };
    let _ = cb(app, value);
    if let Some(c) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        c.on_change = Some(cb);
    }
}

pub(crate) fn call_on_focus(app: &mut AppState, target: usize) {    let Some(cb) = take_focus(app, target) else { return };
    cb(app, target);
    // возвращаем коллбек на место
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_focus = Some(cb);
    }
}

pub(crate) fn call_on_unfocus(app: &mut AppState, target: usize) {
    let Some(cb) = take_unfocus(app, target) else { return };
    cb(app, target);
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_unfocus = Some(cb);
    }
}

// поднимаемся по parent и вызываем on_focus у каждого предка
pub(crate) fn bubble_focus(app: &mut AppState, target: usize) {
    let mut current = target;
    loop {
        let parent = app.elements[current].parent;
        if parent == current { break; } // дошли до root
        call_on_focus(app, parent);
        current = parent;
    }
}

pub(crate) fn bubble_unfocus(app: &mut AppState, target: usize) {
    let mut current = target;
    loop {
        let parent = app.elements[current].parent;
        if parent == current { break; }
        call_on_unfocus(app, parent);
        current = parent;
    }
}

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
