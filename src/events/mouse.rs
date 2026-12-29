use crate::app::AppState;
use crate::element::{ElementData, FocusMode};
use crate::render::Renderer;
use super::Event;
use super::callbacks::{bubble_focus, bubble_unfocus, call_on_click, call_on_focus, call_on_select, call_on_unfocus};
use super::selection::{copy_to_clipboard, is_selectable, pos_in_element, same_selection_group, selection_text};

fn gated(app: &AppState, target: usize) -> bool {
    app.overlay.is_some_and(|o| !app.overlay_mode.mouse && !app.is_inside(target, o))
}

pub(crate) fn do_click(app: &mut AppState, r: &Renderer, x: u16, y: u16, cb_event: Event) {
    let Some(target) = r.hit_test(x, y) else { return };
    if gated(app, target) { return; }
    let element = &app.elements[target];
    if matches!(&element.data, ElementData::BoxData { .. }) {
        app.set_general(target);
        return;
    }
    let mode = element.focus_mode;
    if mode == FocusMode::None && !matches!(&element.data, ElementData::ListData { .. }) {
        return;
    }
    if mode == FocusMode::Click && app.focused != target {
        let old = app.focused;
        call_on_unfocus(app, old);
        bubble_unfocus(app, old);

        call_on_focus(app, target);
        bubble_focus(app, target);
        app.focused = target;
    }
    if matches!(app.elements[target].data, ElementData::InputData { .. }) {
        let pos = pos_in_element(app, r, target, x, y);
        if let ElementData::InputData { caret, .. } = &mut app.elements[target].data {
            *caret = usize::from(pos);
        }
    }
    if let ElementData::ListData { items, selected } = &mut app.elements[target].data
        && let Some(row) = r.geometry_of(target).and_then(|area| usize::try_from(i64::from(y) - area.y).ok())
        && row < items.len()
    {
        *selected = row;
        if call_on_select(app, target, row) { return; }
    }
    if mode != FocusMode::None {
        pointer(app, r, target, cb_event.clone());
        call_on_click(app, target, cb_event);
    }
}

fn pointer(app: &mut AppState, r: &Renderer, target: usize, event: Event) {
    let Some(cb) = app.elements.get(target).filter(|element| element.style.visible)
        .and_then(|element| element.code.as_ref())
        .and_then(|code| code.on_pointer.clone()) else {
        return;
    };
    if let Some(area) = r.geometry_of(target) {
        cb(event, app, area.rect(target));
    }
}

pub(crate) fn mouse_down(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    app.anchor = None;
    app.head = None;
    app.pointer_target = None;
    let Some(target) = r.hit_test(x, y) else { return };
    if gated(app, target) { return; }
    let element = &app.elements[target];
    if element.focus_mode != FocusMode::None
        && element.code.as_ref().is_some_and(|code| code.on_pointer.is_some())
    {
        app.pointer_target = Some(target);
        return;
    }
    if !is_selectable(app, target) { return; }
    let pos = pos_in_element(app, r, target, x, y);
    app.anchor = Some((target, pos));
    app.head = Some((target, pos));
}

pub(crate) fn mouse_drag(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    if let Some(target) = app.pointer_target {
        if !gated(app, target) {
            pointer(app, r, target, Event::MouseDrag { x, y });
        }
        return;
    }
    let Some((el, _)) = app.anchor else { return };
    let Some(target) = r.hit_test(x, y) else { return };
    if gated(app, target) { return; }
    if target != el && !same_selection_group(app, el, target) { return; }
    let pos = pos_in_element(app, r, target, x, y);
    app.head = Some((target, pos));
}

pub(crate) fn mouse_up(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    if let Some(target) = app.pointer_target.take()
        && r.hit_test(x, y) != Some(target)
    {
        if !gated(app, target) {
            pointer(app, r, target, Event::MouseDrag { x, y });
        }
        return;
    }
    mouse_drag(app, r, x, y);
    if let Some(text) = selection_text(app) {
        copy_to_clipboard(&text);
    } else {
        app.anchor = None;
        app.head = None;
        do_click(app, r, x, y, Event::Click { x, y });
    }
}

pub(crate) fn hover(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    if let Some(target) = r.hit_test(x, y) {
        if gated(app, target) { return; }
        if app.hover != Some(target) {
            if let Some(old) = app.hover {
                call_on_unfocus(app, old);
                bubble_unfocus(app, old);
            }
            call_on_focus(app, target);
            bubble_focus(app, target);
            app.hover = Some(target);
        }
        let mode = app.elements.get(target).map_or(FocusMode::None, |el| el.focus_mode);
        let is_container = matches!(
            app.elements.get(target).map(|e| &e.data),
            Some(ElementData::BoxData { .. })
        );
        if mode == FocusMode::Move && !is_container && app.focused != target {
            let old = app.focused;
            call_on_unfocus(app, old);
            bubble_unfocus(app, old);

            call_on_focus(app, target);
            bubble_focus(app, target);
            app.focused = target;
        }
    }
}

pub fn close_overlay(app: &mut AppState) {
    let Some(overlay) = app.overlay else { return };
    app.dirty = true; 
    let old = app.focused;
    call_on_unfocus(app, old);
    bubble_unfocus(app, old);
    app.set_subtree_visible(overlay, false);
    app.overlay = None;
    app.close_general();
    let new = app.focused;
    call_on_focus(app, new);
    bubble_focus(app, new);
}
