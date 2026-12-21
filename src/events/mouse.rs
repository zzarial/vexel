use crate::app::AppState;
use crate::element::ElementData;
use crate::render::Renderer;
use super::Event;
use super::callbacks::{bubble_focus, bubble_unfocus, call_on_click, call_on_focus, call_on_unfocus};
use super::selection::{copy_to_clipboard, is_selectable, pos_in_element, selection_text};

// бывшая ветка Click: hit_test, оверлей, смена фокуса, on_click
pub(crate) fn do_click(app: &mut AppState, r: &Renderer, x: u16, y: u16, cb_event: Event) {
    let target = r.hit_test(x, y);

    if let Some(overlay) = app.overlay {
        let inside = match target {
            Some(t) => app.is_inside(t, overlay),
            None => false,
        };
        if !inside {
            close_overlay(app);
            return;
        }
    }

    if let Some(target) = target {
        // контейнер: клик = сменить активный регион (general). стек не трогаем —
        // это не модалка; повторный клик по текущему региону — no-op.
        // root — тоже контейнер: клик по пустому месту возвращает регион на весь экран
        if matches!(app.elements.get(target).map(|e| &e.data), Some(ElementData::BoxData { .. })) {
            app.set_general(target);
            return;
        }
        let mode = app.elements.get(target).map_or(0, |el| el.focus_mode);
        if mode == 0 { return; } // мёртв для мыши: ни фокуса, ни on_click
        // клик двигает фокус только у mode 1
        if mode == 1 && app.focused != target {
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

// зажали кнопку: якорь (если элемент выделяемый)
pub(crate) fn mouse_down(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    app.anchor = None;
    app.head = None;
    let Some(target) = r.hit_test(x, y) else { return };
    if !is_selectable(app, target) { return; }
    let pos = pos_in_element(app, r, target, x, y);
    app.anchor = Some((target, pos));
    app.head = Some((target, pos));
}

// тянем: едет только голова, якорь стоит на месте
pub(crate) fn mouse_drag(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    let Some((el, _)) = app.anchor else { return };
    let Some(target) = r.hit_test(x, y) else { return };
    if target != el { return; } // выделение живёт внутри одного элемента
    let pos = pos_in_element(app, r, target, x, y);
    app.head = Some((el, pos));
}

// отпустили: что-то выделили -> копируем; нет -> это был клик
pub(crate) fn mouse_up(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    if let Some(text) = selection_text(app) {
        copy_to_clipboard(&text);
        // sel не сбрасываем: подсветка остаётся до Esc или следующего MouseDown
    } else {
        app.anchor = None;
        app.head = None;
        do_click(app, r, x, y, Event::Click { x, y });
    }
}

pub(crate) fn hover(app: &mut AppState, r: &Renderer, x: u16, y: u16) {
    if let Some(target) = r.hit_test(x, y) {
        // 1) hover: кто под курсором — подсветка (on_focus/on_unfocus + всплытие)
        //    едет по нему и всегда честная: ушёл на «мёртвый» элемент или
        //    пустое место — прошлый бокс погас. это НЕ focused
        if app.hover != Some(target) {
            if let Some(old) = app.hover {
                call_on_unfocus(app, old);
                bubble_unfocus(app, old);
            }
            call_on_focus(app, target);
            bubble_focus(app, target);
            app.hover = Some(target);
        }
        // 2) фокус: наведение двигает focused только у mode 2 и только
        //    НЕ-контейнеры. контейнер, забрав focused, сталкивал бы печать
        //    в первый инпут поддерева (правило замены) — подсветка бокса
        //    и без этого работает через app.hover, focused ему не нужен
        let mode = app.elements.get(target).map_or(0, |el| el.focus_mode);
        let is_container = matches!(
            app.elements.get(target).map(|e| &e.data),
            Some(ElementData::BoxData { .. })
        );
        if mode == 2 && !is_container && app.focused != target {
            let old = app.focused;
            call_on_unfocus(app, old);
            bubble_unfocus(app, old);

            call_on_focus(app, target);
            bubble_focus(app, target);
            app.focused = target;
        }
    }
}

// закрыть модалку: спрятать поддерево, снять оверлей, вернуть general и focused
// из стека пар (LIFO). публичная: её зовут и клик снаружи, и кнопки закрытия
pub fn close_overlay(app: &mut AppState) {
    let Some(overlay) = app.overlay else { return };
    app.dirty = true; // экран точно меняется: поддерево скрывается
    let old = app.focused;
    call_on_unfocus(app, old);
    bubble_unfocus(app, old);
    app.hide_subtree(overlay);
    app.overlay = None;
    app.close_general(); // general и focused восстановлены из стека
    let new = app.focused;
    call_on_focus(app, new);
    bubble_focus(app, new);
}
