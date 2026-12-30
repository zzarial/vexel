use std::{ops::ControlFlow, time::Duration};
use crossterm::event::{self, Event as CTEvent, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, MouseButton};

use crate::app::AppState;
use crate::render::Renderer;

mod callbacks;
mod keyboard;
mod mouse;
mod scroll;
mod selection;

pub use callbacks::tick;
pub(crate) use callbacks::{call_on_change, call_on_select};
pub use mouse::close_overlay;
pub use selection::{copy_to_clipboard, delete_selection};
pub(crate) use selection::b64;

#[derive(Clone, PartialEq)]
pub enum Event {
    Click { x: u16, y: u16 },
    MouseDown { x: u16, y: u16 },
    MouseDrag { x: u16, y: u16 },
    MouseUp { x: u16, y: u16 },
    MouseMove { x: u16, y: u16 },
    Scroll { x: u16, y: u16, delta: i16 },
    Copy,
    Paste(String),
    Left,
    ShiftLeft,
    Right,
    ShiftRight,
    Up,
    ShiftUp,
    Down,
    ShiftDown,
    Home,
    ShiftHome,
    End,
    ShiftEnd,
    Delete,
    Key(char),
    Enter,
    Tab,
    Escape,
    Backspace,
}

pub fn poll_event(timeout: Duration) -> bool {
    event::poll(timeout).unwrap_or(false)
}

//переводит crossterm event
pub fn read_event() -> Option<Event> {
    read_terminal_event().ok().flatten()
}

pub(crate) fn read_terminal_event() -> std::io::Result<Option<Event>> {
    Ok(match event::read()? {
        // --- клавиатура ---
        CTEvent::Key(key) if key.kind == KeyEventKind::Press => match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Event::Copy),
            KeyCode::Char(c) if !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => Some(Event::Key(c)),
            KeyCode::Enter => Some(Event::Enter),
            KeyCode::Tab => Some(Event::Tab),
            KeyCode::Esc => Some(Event::Escape),
            KeyCode::Backspace => Some(Event::Backspace),
            KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftUp),
            KeyCode::Up => Some(Event::Up),
            KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftDown),
            KeyCode::Down => Some(Event::Down),
            KeyCode::Left if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftLeft),
            KeyCode::Left => Some(Event::Left),
            KeyCode::Right if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftRight),
            KeyCode::Right => Some(Event::Right),
            KeyCode::Delete => Some(Event::Delete),
            KeyCode::Home if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftHome),
            KeyCode::Home => Some(Event::Home),
            KeyCode::End if key.modifiers.contains(KeyModifiers::SHIFT) => Some(Event::ShiftEnd),
            KeyCode::End => Some(Event::End),
            _ => None,
        },
        // --- мышь ---
        CTEvent::Mouse(m) => match m.kind {
            MouseEventKind::Down(MouseButton::Left) => Some(Event::MouseDown { x: m.column, y: m.row }),
            MouseEventKind::Drag(MouseButton::Left) => Some(Event::MouseDrag { x: m.column, y: m.row }),
            MouseEventKind::Up(MouseButton::Left) => Some(Event::MouseUp { x: m.column, y: m.row }),
            MouseEventKind::Moved => Some(Event::MouseMove { x: m.column, y: m.row }),
            MouseEventKind::ScrollUp => Some(Event::Scroll { x: m.column, y: m.row, delta: -2 }),
            MouseEventKind::ScrollDown => Some(Event::Scroll { x: m.column, y: m.row, delta: 2 }),
            _ => None,
        },
        // --- вставка ---
        CTEvent::Paste(text) => Some(Event::Paste(text)),
        _ => None, // Focus/Resize затычка
    })
}

//диспетчер: берёт событие и решает, какому элементу его отдать
pub fn dispatch(event: Event, app: &mut AppState, r: &Renderer) {
    dispatch_event(event, app, r);
}

pub(crate) fn dispatch_run_event(event: Event, app: &mut AppState, r: &Renderer) -> ControlFlow<()> {
    let escape = matches!(event, Event::Escape);
    let handled = dispatch_event(event, app, r);
    if !escape || handled {
        return ControlFlow::Continue(());
    }
    if app.overlay.is_none() {
        return ControlFlow::Break(());
    }
    close_overlay(app);
    ControlFlow::Continue(())
}

fn dispatch_event(event: Event, app: &mut AppState, r: &Renderer) -> bool {
    if !matches!(event, Event::Scroll { .. }) {
        app.dirty = true;
    }
    match event {
        Event::Delete | Event::Backspace => {
            return selection::delete_selection(app) || keyboard::cascade(app, event);
        }
        Event::Key(_) | Event::Left | Event::Right
        | Event::Enter | Event::Tab | Event::Escape | Event::Up | Event::Down
        | Event::Home | Event::End | Event::Paste(_) => return keyboard::cascade(app, event),
        Event::Click { x, y } => mouse::do_click(app, r, x, y, Event::Click { x, y }),
        Event::MouseDown { x, y } => mouse::mouse_down(app, r, x, y),
        Event::MouseDrag { x, y } => mouse::mouse_drag(app, r, x, y),
        Event::MouseUp { x, y } => mouse::mouse_up(app, r, x, y),
        Event::ShiftLeft | Event::ShiftRight | Event::ShiftUp | Event::ShiftDown | Event::ShiftHome | Event::ShiftEnd => selection::shift_move(app, event),
        Event::Copy => selection::copy_selection(app),
        Event::MouseMove { x, y } => mouse::hover(app, r, x, y),
        Event::Scroll { x, y, delta } => scroll::scroll(app, r, x, y, delta),
    }
    false
}
