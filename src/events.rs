use std::time::Duration;
use crossterm::event::{self, Event as CTEvent, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, MouseButton};

use crate::app::AppState;
use crate::element::{Element, ElementData, FocusCb, KeyCb};
use crate::layout::content_inset;

#[derive(Clone, PartialEq)]
pub enum Event {
    Click { x: u16, y: u16 },          // совместимость: диспатч шлёт его колбэкам при клике без выделения
    MouseDown { x: u16, y: u16 },      // зажали кнопку: якорь выделения
    MouseDrag { x: u16, y: u16 },      // тянем с зажатой кнопкой: едет голова
    MouseUp { x: u16, y: u16 },        // отпустили: копирование или клик
    MouseMove { x: u16, y: u16 },      // hover без кнопки: только фокус
    Copy,                              // Ctrl+C: скопировать выделение
    Paste(String),                     // bracketed paste: терминал прислал СОДЕРЖИМОЕ клипборда
    Left,
    ShiftLeft,
    Right,
    ShiftRight,
    Home,
    End,
    Delete,
    Key(char),
    Enter,
    Tab,
    Escape,
    Up,
    Down,
    Backspace,
}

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
            // Ctrl+C — копирование, ловим ДО текстового фильтра
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Event::Copy),
            KeyCode::Char(c) if !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => Some(Event::Key(c)),
            KeyCode::Enter => Some(Event::Enter),
            KeyCode::Tab => Some(Event::Tab),
            KeyCode::Esc => Some(Event::Escape),
            KeyCode::Backspace => Some(Event::Backspace),
            KeyCode::Up => Some(Event::Up),
            KeyCode::Down => Some(Event::Down),
            // модификаторные ветки СТРОГО выше обычных: матч идёт сверху
            // вниз, и безгвардованная ветка съела бы Shift-вариант
            KeyCode::Left if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftLeft),
            KeyCode::Left => Some(Event::Left),    // каретка
            KeyCode::Right if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftRight),
            KeyCode::Right => Some(Event::Right),
            KeyCode::Delete => Some(Event::Delete),
            KeyCode::Home => Some(Event::Home),
            KeyCode::End => Some(Event::End),
            // Ctrl+V как клавиша игнорируется: содержимое клипборда приложению
            // недоступно, терминал шлёт его отдельным событием (см. Paste ниже).
            // Включить: EnableBracketedPaste в main-цикле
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
        // --- вставка ---
        // bracketed paste: терминал сам передаёт СОДЕРЖИМОЕ клипборда (Ctrl+V,
        // Shift+Insert, средняя кнопка — как в терминале принято)
        CTEvent::Paste(text) => Some(Event::Paste(text)),
        _ => None, // Focus/Resize затычка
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
        // ── клавиатура: цепочка из 4 шагов ──
        // 1. root — системный слой (хоткеи-комбинации; текст root не ест — контракт)
        // 2. дети general: focused спрашивают первым, затем остальные
        //    в порядке объявления; съевший становится focused (самофокус)
        // 3. focused, если он вне поддерева general
        // 4. все focus_mode=3 — глобальный хвост, страховочная сеть
        // никто не съел — событие умирает
        Event::Key(_) | Event::Backspace | Event::Delete | Event::Left | Event::Right
        | Event::Enter | Event::Tab | Event::Escape | Event::Up | Event::Down
        | Event::Home | Event::End | Event::Paste(_) => {
            // «обычная» клавиша схлопывает выделение (как в редакторах):
            // сдвиг каретки, ввод текста — выделение умирает
            app.anchor = None;
            app.head = None;
            if call_on_key(app, 0, event.clone()) { return; } // root: без самофокуса
            if chain_general(app, event.clone()) { return; }
            // focused вне general — его спрашивают последним из живых
            if app.focused != 0 && !is_inside(app, app.focused, app.general_focused)
                && call_on_key(app, app.focused, event.clone()) { return; }
            chain_tail(app, event);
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
            if let Some(text) = selection_text(app) {
                copy_to_clipboard(&text);
                // sel не сбрасываем: подсветка остаётся до Esc или следующего MouseDown
            } else {
                app.anchor = None;
                app.head = None;
                do_click(app, r, x, y, Event::Click { x, y });
            }
        }
        // Shift+Left/Right: клавиатурное выделение. Выделение живёт в
        // AppState (anchor/head), поэтому им управляет dispatch, а не элемент.
        // 1) выделения не было — anchor сажается в каретку фокусного инпута
        // 2) head едет на один символ с clamp в [0, selectable_len]
        // 3) каретка элемента, где сидит head, следует за ним
        Event::ShiftLeft | Event::ShiftRight => {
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
        Event::Copy => {
            if let Some(text) = selection_text(app) {
                copy_to_clipboard(&text);
            }
        }
        Event::MouseMove { x, y } => {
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
    }
}

// ── каскад: активный регион, первый съевший останавливает ──

// ── цепочка клавиатурных событий: шаг 2 и шаг 4 ──

// кандидаты шага 2: дети general в глубину, порядок объявления = приоритет.
// сам general не спрашивается (только дети); mode-3 не участвует — его место в хвосте
fn collect_children(app: &AppState, index: usize, out: &mut Vec<usize>) {
    for &child in &app.elements[index].children {
        let el = &app.elements[child];
        if !el.style.visible { continue; } // скрытая ветка не участвует в роутинге
        if el.focus_mode == 3 { continue; }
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
    if el.focus_mode == 3 { out.push(index); }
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

// системное редактирование инпута больше не живёт в dispatch: дефолтный
// on_key из Element::input ест печать/Backspace/Delete/каретку/вставку сам

// текст выделения (уже с обрезанным хвостом) или None:
// нет выделения / пустое / одни пробелы
fn selection_text(app: &AppState) -> Option<String> {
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
    let len = el.data.selectable_len(); // хвостовые пробелы мышь «не видит»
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

fn take_focus(app: &mut AppState, target: usize) -> Option<FocusCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_focus.take()
}
fn take_unfocus(app: &mut AppState, target: usize) -> Option<FocusCb> {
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

// закрыть модалку: спрятать поддерево, снять оверлей, вернуть general и focused
// из стека пар (LIFO). публичная: её зовут и клик снаружи, и кнопки закрытия
pub fn close_overlay(app: &mut AppState) {
    let Some(overlay) = app.overlay else { return };
    app.dirty = true; // экран точно меняется: поддерево скрывается
    let old = app.focused;
    call_on_unfocus(app, old);
    bubble_unfocus(app, old);
    hide_subtree(app, overlay);
    app.overlay = None;
    app.close_general(); // general и focused восстановлены из стека
    let new = app.focused;
    call_on_focus(app, new);
    bubble_focus(app, new);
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

fn take_tick(app: &mut AppState, target: usize) -> Option<FocusCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_tick.take()
}

// колбэк лежит внутри app, а вызывать его надо С app -> take на время вызова
fn take_key(app: &mut AppState, target: usize) -> Option<KeyCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_key.take()
}
fn take_click(app: &mut AppState, target: usize) -> Option<KeyCb> {
    app.elements.get_mut(target)?.code.as_mut()?.on_click.take()
}

fn call_on_key(app: &mut AppState, target: usize, event: Event) -> bool {
    let Some(cb) = take_key(app, target) else { return false };
    let eaten = cb(event, app); // true = съел, false = не моё, едет дальше по каскаду
    // колбэк мог удалить элемент -> put через get_mut, не индексация
    if let Some(code) = app.elements.get_mut(target).and_then(|e| e.code.as_mut()) {
        code.on_key = Some(cb);
    }
    eaten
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
