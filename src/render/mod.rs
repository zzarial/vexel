use std::io::{self, Write};
use crate::app::AppState;
use crate::layout::{layout_frame, Geometry, Layout, Rect};
use crate::style::{Color, NamedColor, Theme};

use unicode_width::UnicodeWidthChar;

use crossterm::{
    cursor::{MoveTo, Hide, Show},
    event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture},
    style::{Color as CTColor, Print, SetForegroundColor, SetBackgroundColor, SetAttribute, Attribute},
    terminal::{self, Clear, ClearType, enable_raw_mode, disable_raw_mode},
    ExecutableCommand, QueueableCommand,
};

mod buffer;
mod draw;
mod dot_layer;
#[cfg(test)]
#[path = "../../tests/render_core/mod.rs"]
mod core_tests;
#[cfg(test)]
#[path = "../../tests/scroll/mod.rs"]
mod scroll_tests;

pub use buffer::{diff, Buffer, Cell};
pub use dot_layer::DotLayer;
use dot_layer::{DotImages, DotLayers};

use buffer::{changed_cells, COVER};
use draw::{draw_element, modal_font_available};

// владеет бек буфером между кадрами
pub struct Renderer {
    back: Buffer,
    front: Buffer,
    dots: DotLayers,
    layout: Layout,
    terminal: Option<TerminalSession>,
    modal_font: bool,
    last_theme: Option<Theme>, // тема прошлого кадра: смена ЛЮБОГО поля темы
                               // (фон, палитра, selection) меняет маппинг
                               // Named-цветов, а diff сравнивает значения
                               // буфера и маппинг не видит — нужен полный сброс
}

impl Default for Renderer {
    fn default() -> Self { Self::new() }
}

impl Renderer {
    pub fn new() -> Self {
        Self { back: Buffer::new(0, 0), front: Buffer::new(0, 0), dots: DotLayers::new(), layout: Layout::default(), terminal: None, modal_font: false, last_theme: None }
    }

    pub(crate) fn with_terminal_input() -> io::Result<Self> {
        Ok(Self { terminal: Some(TerminalSession::start(true)?), modal_font: modal_font_available(), ..Self::new() })
    }

    pub fn render(&mut self, app: &AppState) -> io::Result<()> {
        if self.terminal.is_none() {
            self.terminal = Some(TerminalSession::start(false)?);
            self.modal_font = modal_font_available();
        }

        let mut stdout = io::stdout();
        let (trm_w, trm_h) = terminal::size()?;
        let theme = &app.theme;
        //ресайз терминала. буферы несовместимы, полный сброс
        let resized = self.back.width != trm_w || self.back.height != trm_h;
        if resized {
            stdout.execute(Clear(ClearType::All))?;
            self.back = Buffer::new(trm_w, trm_h);
            self.front = Buffer::new(trm_w, trm_h);
        }

        // тема сменилась (любое поле, включая палитру): полный сброс —
        // чистый терминал + пустой back, чтобы diff перекрасил ВСЁ
        let theme_changed = self.last_theme.as_ref() != Some(theme);
        if theme_changed {
            stdout.execute(Clear(ClearType::All))?;
            self.back = Buffer::new(trm_w, trm_h);
            // и синхронизируем ФОН САМОГО ТЕРМИНАЛА (OSC 11): его паддинги
            // лежат за пределами нашей сетки. Rgb-фон красим сами, Named =
            // «верни дефолт терминала» — это OSC 111
            {
                use std::io::Write;
                match theme.background {
                    Color::Rgb(rgb) => {
                        let _ = stdout.write_all(
                            format!("\x1b]11;rgb:{:02x}/{:02x}/{:02x}\x1b\\", rgb.r, rgb.g, rgb.b).as_bytes(),
                        );
                    }
                    Color::Named(_) => {
                        let _ = stdout.write_all(b"\x1b]111\x1b\\");
                    }
                }
            }
            self.last_theme = Some(theme.clone());
        }

        //1 заполняем фронт буфер (без stdout)
        self.draw_frame(app, trm_w, trm_h);
        if let Some(terminal) = &mut self.terminal {
            terminal.dot_images.invalidate_foot(&mut self.back, &self.front, &self.dots);
        }

        //2 сравнение буферов, в stdout уезжает только разница
        // кэш цветов: слать SGR только при смене; Attribute::Reset сбрасывает и цвета
        let mut last_fg = None;
        let mut last_bg: Option<Option<Color>> = None;
        let default_attrs = (false, false, false, false);
        let mut last_attrs = default_attrs;
        let mut next_cursor = None;
        for (x, y, cell) in changed_cells(&self.back, &self.front) {
            if cell.ch == COVER { continue; } // правая половина широкого чара уже на экране
            if next_cursor != Some((x, y)) {
                stdout.queue(MoveTo(x, y))?;
            }
            // печатные ASCII двигают курсор на колонку, широкие чары — на две
            next_cursor = match cell.ch.width() {
                Some(2) => Some((x.saturating_add(2), y)),
                _ => matches!(cell.ch, ' '..='~').then_some((x.saturating_add(1), y)),
            };
            let attrs = (cell.bold, cell.italic, cell.underline, cell.strike);
            if last_attrs != attrs {
                if last_attrs != default_attrs {
                    stdout.queue(SetAttribute(Attribute::Reset))?;
                    last_fg = None;
                    last_bg = None;
                }
                if cell.bold { stdout.queue(SetAttribute(Attribute::Bold))?; }
                if cell.italic { stdout.queue(SetAttribute(Attribute::Italic))?; }
                if cell.underline { stdout.queue(SetAttribute(Attribute::Underlined))?; }
                if cell.strike { stdout.queue(SetAttribute(Attribute::CrossedOut))?; }
                last_attrs = attrs;
            }
            let fg = match cell.fg {
                Color::Named(role @ (NamedColor::Text | NamedColor::Muted)) => {
                    to_terminal(theme.ink_on(role, cell.bg.unwrap_or(theme.background)))
                }
                color => to_ct(color, theme),
            };
            if last_fg != Some(fg) {
                stdout.queue(SetForegroundColor(fg))?;
                last_fg = Some(fg);
            }
            // без фона в терминале останется фон предыдущей ячейки, поэтому None = Reset
            if last_bg != Some(cell.bg) {
                match cell.bg {
                    Some(bg) => { stdout.queue(SetBackgroundColor(to_ct(bg, theme)))?; }
                    None => { stdout.queue(SetBackgroundColor(CTColor::Reset))?; }
                }
                last_bg = Some(cell.bg);
            }
            stdout.queue(Print(cell.ch))?;
        }
        if last_attrs != default_attrs {
            stdout.queue(SetAttribute(Attribute::Reset))?;
        }
        if let Some(terminal) = &mut self.terminal {
            terminal.dot_images.update(&mut stdout, &self.dots, resized || theme_changed)?;
        }
        stdout.flush()?;

        //3 свап: фронт становится бек буфером
        std::mem::swap(&mut self.back, &mut self.front);
        Ok(())
    }
    // ресайз терминала: сравнить текущий размер с прошлым. дешёвый ioctl-запрос,
    // вызывается каждый оборот цикла ДО проверки dirty
    pub fn size_changed(&self) -> bool {
        match terminal::size() {
            Ok((w, h)) => self.back.width != w || self.back.height != h,
            Err(_) => false,
        }
    }

    /// Returns the part of the element on screen inside its scroll viewport.
    pub fn rect_of(&self, index: usize) -> Option<Rect> {
        self.layout.placements.get(index).map(|placement| placement.visible.rect(index))
    }

    pub(crate) fn geometry_of(&self, index: usize) -> Option<Geometry> {
        self.layout.placements.get(index).map(|placement| placement.area)
    }

    pub(crate) fn max_scroll(&self, index: usize) -> i64 {
        self.layout.placements.get(index).map_or(0, |placement| placement.max_scroll)
    }

    /// Paints a frame in memory and updates layout for hit testing.
    pub fn draw_frame(&mut self, app: &AppState, w: u16, h: u16) -> &Buffer {
        if self.front.width != w || self.front.height != h {
            self.front = Buffer::new(w, h);
        }
        self.dots.clear();
        self.front.cells.fill(Cell { bg: Some(app.theme.background), ..Default::default() });
        self.layout = layout_frame(app, w, h);
        for (&index, offset) in &app.scroll_offsets {
            offset.set(offset.get().clamp(0, self.max_scroll(index)));
        }
        for &index in &self.layout.paint_order {
            draw_element(&mut self.front, &mut self.dots, self.layout.placements[index], app, &app.elements[index], self.modal_font);
        }
        &self.front
    }

    /// Returns the buffer prepared by `draw_frame`, before any terminal buffer swap.
    pub fn prepared_frame(&self) -> &Buffer {
        &self.front
    }

    pub fn hit_test(&self, x: u16, y: u16) -> Option<usize> {
        self.layout.paint_order.iter().rev().copied()
            .find(|&index| self.layout.placements[index].visible.contains(x, y))
    }
}

struct TerminalSession {
    raw_mode_enabled_here: bool,
    input_modes: bool,
    dot_images: DotImages,
}

impl TerminalSession {
    fn start(input_modes: bool) -> io::Result<Self> {
        let raw_mode_enabled_here = !terminal::is_raw_mode_enabled()?;
        if raw_mode_enabled_here {
            enable_raw_mode()?;
        }

        // Set up cleanup before writing anything to the terminal.
        let session = Self { raw_mode_enabled_here, input_modes, dot_images: DotImages::new() };
        let mut stdout = io::stdout();
        stdout.execute(Hide)?;
        if input_modes {
            stdout.execute(EnableMouseCapture)?;
            stdout.execute(EnableBracketedPaste)?;
        }
        Ok(session)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        let _ = self.dot_images.clear(&mut stdout);
        if self.input_modes {
            let _ = stdout.execute(DisableBracketedPaste);
            let _ = stdout.execute(DisableMouseCapture);
        }
        let _ = stdout.execute(SetAttribute(Attribute::Reset));
        let _ = stdout.execute(Show);
        let _ = stdout.write_all(b"\x1b]111\x1b\\");
        let _ = stdout.flush();
        if self.raw_mode_enabled_here {
            let _ = disable_raw_mode();
        }
    }
}

//named через тему: юзерская палитра перекрывает дефолт. Rgb идёт как есть
fn to_ct(c: Color, theme: &Theme) -> CTColor {
    to_terminal(match c {
        Color::Rgb(_) => c,
        Color::Named(n) => theme.color(n),
    })
}

fn to_terminal(c: Color) -> CTColor {
    match c {
        Color::Rgb(rgb) => CTColor::Rgb { r: rgb.r, g: rgb.g, b: rgb.b },
        Color::Named(n) => match n {
            NamedColor::Black => CTColor::Black,
            NamedColor::Red => CTColor::DarkRed,
            NamedColor::Green => CTColor::DarkGreen,
            NamedColor::Yellow => CTColor::DarkYellow,
            NamedColor::Blue => CTColor::DarkBlue,
            NamedColor::Magenta => CTColor::DarkMagenta,
            NamedColor::Cyan => CTColor::DarkCyan,
            NamedColor::White => CTColor::Grey,
            NamedColor::BrightBlack => CTColor::DarkGrey,
            NamedColor::BrightRed => CTColor::Red,
            NamedColor::BrightGreen => CTColor::Green,
            NamedColor::BrightYellow => CTColor::Yellow,
            NamedColor::BrightBlue => CTColor::Blue,
            NamedColor::BrightMagenta => CTColor::Magenta,
            NamedColor::BrightCyan => CTColor::Cyan,
            NamedColor::BrightWhite => CTColor::White,
            NamedColor::Text => CTColor::Grey,
            NamedColor::Muted | NamedColor::Outline => CTColor::DarkGrey,
            NamedColor::Surface => CTColor::Black,
            NamedColor::Accent => CTColor::Cyan,
            NamedColor::Success => CTColor::Green,
            NamedColor::Warning => CTColor::Yellow,
            NamedColor::Danger => CTColor::Red,
        },
    }
}
