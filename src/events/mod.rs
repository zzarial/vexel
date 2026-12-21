use std::time::Duration;
use crossterm::event::{self, Event as CTEvent, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, MouseButton};

use crate::app::AppState;
use crate::render::Renderer;

mod callbacks;
mod keyboard;
mod mouse;
mod selection;

pub use callbacks::tick;
pub use mouse::close_overlay;
pub use selection::copy_to_clipboard;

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
pub fn dispatch(event: Event, app: &mut AppState, r: &Renderer) {
    app.dirty = true;
    // Esc снимает выделение (и всё равно идёт в on_key фокуса)
    if let Event::Escape = event {
        app.anchor = None;
        app.head = None;
    }
    match event {
        // ── клавиатура: цепочка из 4 шагов ──
        Event::Key(_) | Event::Backspace | Event::Delete | Event::Left | Event::Right
        | Event::Enter | Event::Tab | Event::Escape | Event::Up | Event::Down
        | Event::Home | Event::End | Event::Paste(_) => keyboard::cascade(app, event),
        // совместимость: кто-то может прислать Click руками
        Event::Click { x, y } => mouse::do_click(app, r, x, y, Event::Click { x, y }),
        Event::MouseDown { x, y } => mouse::mouse_down(app, r, x, y),
        Event::MouseDrag { x, y } => mouse::mouse_drag(app, r, x, y),
        Event::MouseUp { x, y } => mouse::mouse_up(app, r, x, y),
        Event::ShiftLeft | Event::ShiftRight => selection::shift_move(app, event),
        Event::Copy => selection::copy_selection(app),
        Event::MouseMove { x, y } => mouse::hover(app, r, x, y),
    }
}
