use crate::app::AppState;
use crate::element::FocusMode;
use super::Event;
use super::callbacks::call_on_key;

fn collect_children(app: &AppState, index: usize, out: &mut Vec<usize>) {
    for &child in &app.elements[index].children {
        let el = &app.elements[child];
        if !el.style.visible { continue; } // скрытая ветка не участвует в роутинге
        if el.focus_mode == FocusMode::Chain { continue; }
        collect_children(app, child, out);
        out.push(child);
    }
}

fn admitted(app: &AppState, index: usize) -> bool {
    app.overlay.is_none_or(|o| app.overlay_mode.keys || app.is_inside(index, o))
}

fn chain_general(app: &mut AppState, event: Event) -> bool {
    let general = app.general_focused;
    let mut order = Vec::new();
    collect_children(app, general, &mut order);
    if let Some(pos) = order.iter().position(|&i| i == app.focused) {
        let idx = order.remove(pos);
        order.insert(0, idx);
    }
    for index in order {
        if !admitted(app, index) { continue; }
        if call_on_key(app, index, event.clone()) {
            if app.general_focused == general {
                app.focused = index;
            }
            return true;
        }
    }
    false
}

fn chain_tail(app: &mut AppState, event: Event) -> bool {
    let mut order = Vec::new();
    collect_tail(app, 0, &mut order);
    for index in order {
        if call_on_key(app, index, event.clone()) { return true; }
    }
    false
}

fn collect_tail(app: &AppState, index: usize, out: &mut Vec<usize>) {
    let el = &app.elements[index];
    if !el.style.visible { return; }
    for &child in &el.children {
        collect_tail(app, child, out);
    }
    if el.focus_mode == FocusMode::Chain && admitted(app, index) { out.push(index); }
}

pub(crate) fn cascade(app: &mut AppState, event: Event) -> bool {
    // 1. root
    // 2. дети general
    // 3. focused
    // 4. все focus_mode=Chain
    let handled = call_on_key(app, 0, event.clone())
        || chain_general(app, event.clone())
        || (app.focused != 0
            && !app.is_inside(app.focused, app.general_focused)
            && admitted(app, app.focused)
            && call_on_key(app, app.focused, event.clone()))
        || chain_tail(app, event);
    if handled {
        app.anchor = None;
        app.head = None;
    }
    handled
}
