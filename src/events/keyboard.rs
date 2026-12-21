use crate::app::AppState;
use crate::element::FocusMode;
use super::Event;
use super::callbacks::call_on_key;

// ── цепочка клавиатурных событий: шаг 2 и шаг 4 ──

// кандидаты шага 2: дети general в глубину, порядок объявления = приоритет.
// сам general не спрашивается (только дети); mode-3 не участвует — его место в хвосте
fn collect_children(app: &AppState, index: usize, out: &mut Vec<usize>) {
    for &child in &app.elements[index].children {
        let el = &app.elements[child];
        if !el.style.visible { continue; } // скрытая ветка не участвует в роутинге
        if el.focus_mode == FocusMode::Chain { continue; }
        collect_children(app, child, out);
        out.push(child);
    }
}

// шаг 2: focused (если внутри general) — голова очереди, потом остальные.
// съевший становится focused: «тот, кто принял, принимает следующие»
fn chain_general(app: &mut AppState, event: Event) -> bool {
    // кандидаты собираем заранее: колбэки мутируют app, идти по живому
    // дереву во время вызовов нельзя (borrow checker прав)
    let mut order = Vec::new();
    collect_children(app, app.general_focused, &mut order);
    if let Some(pos) = order.iter().position(|&i| i == app.focused) {
        let idx = order.remove(pos);
        order.insert(0, idx); // держатель ручки спрашивает первым
    }
    for index in order {
        if call_on_key(app, index, event.clone()) {
            app.focused = index; // самофокус
            return true;
        }
    }
    false
}

// шаг 4: все focus_mode=3 дерева, порядок обхода. без самофокуса:
// хвост — страховочная сеть, не ось каретки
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
    if el.focus_mode == FocusMode::Chain { out.push(index); }
}

// ── каскад: активный регион, первый съевший останавливает ──

// «обычная» клавиша схлопывает выделение (как в редакторах):
// сдвиг каретки, ввод текста — выделение умирает
pub(crate) fn cascade(app: &mut AppState, event: Event) {
    app.anchor = None;
    app.head = None;
    // 1. root — системный слой (хоткеи-комбинации; текст root не ест — контракт)
    // 2. дети general: focused спрашивают первым, затем остальные
    //    в порядке объявления; съевший становится focused (самофокус)
    // 3. focused, если он вне поддерева general
    // 4. все focus_mode=3 — глобальный хвост, страховочная сеть
    // никто не съел — событие умирает
    if call_on_key(app, 0, event.clone()) { return; } // root: без самофокуса
    if chain_general(app, event.clone()) { return; }
    // focused вне general — его спрашивают последним из живых
    if app.focused != 0 && !app.is_inside(app.focused, app.general_focused)
        && call_on_key(app, app.focused, event.clone()) { return; }
    chain_tail(app, event);
}
