use std::io::{self, Write};
use crate::{AppState, Element, ElementData, Color, NamedColor, Theme};
use crate::layout::{content_inset, measure_tree};

use crossterm::{
    cursor::{MoveTo, Hide, Show},
    style::{Color as CTColor, Print, SetForegroundColor, SetBackgroundColor, SetAttribute, Attribute},
    terminal::{self, Clear, ClearType, enable_raw_mode, disable_raw_mode},
    ExecutableCommand, QueueableCommand,
};

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {//символ
    pub ch: char,
    pub fg: Color,
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self { ch: ' ', fg: Color::WHITE, bg: None, bold: false, italic: false, underline: false }
    }
}

pub struct Buffer {//i = y * width + x
    pub width: u16,
    pub height: u16,
    pub cells: Vec<Cell>,
}

impl Buffer {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width as usize * height as usize],
        }
    }

    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        if x >= self.width || y >= self.height { return; }//за пределами экрана - обрезание
        let i = y as usize * self.width as usize + x as usize;
        self.cells[i] = cell;
    }
}

// разница между кадрами: только изменившиеся ячейки
pub fn diff(old: &Buffer, new: &Buffer) -> Vec<(u16, u16, Cell)> {//сравнение прошлого и текущего кадров
    let mut out = Vec::new();
    if new.width == 0 { return out; } // деление на ширину ниже
    // буферы разного размера бывают только сразу после ресайза, render их сбрасывает
    let len = old.cells.len().min(new.cells.len());
    for i in 0..len {
        if old.cells[i] != new.cells[i] {
            let x = (i % new.width as usize) as u16;
            let y = (i / new.width as usize) as u16;
            out.push((x, y, new.cells[i]));
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct Rect {//прямоугольник
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub index: usize,
}

// владеет бек буфером между кадрами
pub struct Renderer {
    back: Buffer,
    front: Buffer,
    rects: Vec<Rect>,
    initialized: bool,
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
        Self { back: Buffer::new(0, 0), front: Buffer::new(0, 0), rects: Vec::new(), initialized: false, last_theme: None }
    }

    pub fn render(&mut self, app: &AppState) -> io::Result<()> {
        let mut stdout = io::stdout();

        if !self.initialized {
            enable_raw_mode()?;
            stdout.execute(Hide)?;
            self.initialized = true;
        }

        let (trm_w, trm_h) = terminal::size()?;
        let theme = &app.theme;
        //ресайз терминала. буферы несовместимы, полный сброс
        if self.back.width != trm_w || self.back.height != trm_h {
            stdout.execute(Clear(ClearType::All))?;
            self.back = Buffer::new(trm_w, trm_h);
            self.front = Buffer::new(trm_w, trm_h);
        }

        // тема сменилась (любое поле, включая палитру): полный сброс —
        // чистый терминал + пустой back, чтобы diff перекрасил ВСЁ
        if self.last_theme.as_ref() != Some(theme) {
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
        self.front.cells.fill(Cell { ch: ' ', fg: Color::WHITE, bg: Some(theme.background), ..Default::default() });
        self.rects = measure_tree(app, trm_w, trm_h);
        let root = &app.elements[0];
        draw_element(&mut self.front, &self.rects, app, root);

        //2 сравнение буферов, в stdout уезжает только разница
        // кэш цветов: слать SGR только при смене; Attribute::Reset сбрасывает и цвета
        let mut last_fg: Option<Color> = None;
        let mut last_bg: Option<Option<Color>> = None;
        for (x, y, cell) in diff(&self.back, &self.front) {
            stdout.queue(MoveTo(x, y))?;
            if last_fg != Some(cell.fg) {
                stdout.queue(SetForegroundColor(to_ct(cell.fg, theme)))?;
                last_fg = Some(cell.fg);
            }
            // без фона в терминале останется фон предыдущей ячейки, поэтому None = Reset
            if last_bg != Some(cell.bg) {
                match cell.bg {
                    Some(bg) => { stdout.queue(SetBackgroundColor(to_ct(bg, theme)))?; }
                    None => { stdout.queue(SetBackgroundColor(CTColor::Reset))?; }
                }
                last_bg = Some(cell.bg);
            }
            // атрибуты: включаем → печатаем → сбрасываем (иначе залипнут на следующие ячейки)
            if cell.bold { stdout.queue(SetAttribute(Attribute::Bold))?; }
            if cell.italic { stdout.queue(SetAttribute(Attribute::Italic))?; }
            if cell.underline { stdout.queue(SetAttribute(Attribute::Underlined))?; }
            stdout.queue(Print(cell.ch))?;
            if cell.bold || cell.italic || cell.underline {
                stdout.queue(SetAttribute(Attribute::Reset))?;
                last_fg = None;// Reset сбросил и цвета
                last_bg = None;
            }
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

    // Rect элемента по индексу (нужен выделению: перевод мыши в позицию символа)
    pub fn rect_of(&self, index: usize) -> Option<Rect> {
        self.rects.get(index).copied()
    }

    pub fn hit_test(&self, x: u16, y: u16) -> Option<usize> {
        let (x, y) = (x as u32, y as u32);//u32: x+w может переполнить u16
        for r in self.rects.iter().rev() {
            if x >= r.x as u32 && x < r.x as u32 + r.w as u32 && y >= r.y as u32 && y < r.y as u32 + r.h as u32 {
                return Some(r.index);
            }
        }
        None
    }
}

// терминал возвращается в нормальное состояние даже при панике
impl Drop for Renderer {
    fn drop(&mut self) {
        if !self.initialized { return; }
        let mut stdout = io::stdout();
        let _ = disable_raw_mode();
        let _ = stdout.execute(Show);
        // вернуть терминалу его собственный фон (мы красили его через OSC 11)
        use std::io::Write;
        let _ = stdout.write_all(b"\x1b]111\x1b\\");
        let _ = stdout.flush();
    }
}

fn draw_element(buf: &mut Buffer, rects: &[Rect], app: &AppState, el: &Element) {
    if !el.style.visible { return; }// скрытый элемент не рисуется и в rects не попадает
    // весь размер решён в layout: draw только читает готовый Rect
    let r = rects[el.index];
    match &el.data {
        ElementData::LabelData(_) => draw_label(buf, el, r, &app.theme),
        ElementData::TextData(_) => draw_text(buf, app, el, r),
        ElementData::BoxData { is_rounded: _ } => draw_box_sized(buf, el, r.x, r.y, r.w, r.h, &app.theme),
        ElementData::ButtonData { .. } => draw_button(buf, el, r, &app.theme),
        ElementData::InputData { .. } => draw_input(buf, app, el, r),
        ElementData::ListData { .. } => draw_list(buf, el, r, &app.theme),
    }

    for &child_idx in &el.children {
        draw_element(buf, rects, app, &app.elements[child_idx]);
    }
}

// буква внутри выделенного диапазона? правая граница не входит:
// якорь == голова (просто клик) -> выделение пустое
fn is_selected(pos: usize, sel: Option<(usize, usize)>) -> bool {
    matches!(sel, Some((start, end)) if start <= pos && pos < end)
}

fn draw_text(buf: &mut Buffer, app: &AppState, el: &Element, r: Rect) {
    let ElementData::TextData(text) = &el.data else { return };
    draw_text_common(buf, el, text, r, &app.theme, app.sel_range(el.index));
}
fn draw_label(buf: &mut Buffer, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::LabelData(text) = &el.data else { return };
    draw_text_common(buf, el, text, r, theme, None); // служебный: не выделяется
}
fn draw_text_common(buf: &mut Buffer, el: &Element, text: &str, r: Rect, theme: &Theme, sel: Option<(usize, usize)>) {
    // нулевой размер = элементу не хватило места, рисовать нечего
    if r.w == 0 || r.h == 0 { return; }
    let (x, y) = (r.x, r.y);
    let (fg, bg) = (el.style.color, el.style.background);
    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();

    // height = 0 у текста трактуем как одну строку, иначе фон пропал бы совсем
    if let Some(bg) = bg {
        let rows = r.h.max(1);
        for row in 0..rows {
            for col in 0..r.w {
                buf.set(x.saturating_add(col), y.saturating_add(row), Cell { ch: ' ', fg, bg: Some(bg), bold, italic, underline });
            }
        }
    }
    if el.style.border.is_some() {
        draw_box_sized(buf, el, x, y, r.w, r.h, theme);
    }

    let inset = content_inset(el);
    let tx = x.saturating_add(inset);
    let ty = y.saturating_add(inset);
    // перенос строк: как в draw_input. pos = row * line_len + col —
    // та же формула, что и в pos_in_element, так что выделение совпадает с мышью
    let line_len = r.w.saturating_sub(inset.saturating_mul(2)).max(1) as usize;
    let rows = r.h.saturating_sub(inset.saturating_mul(2)).max(1) as usize;
    for (pos, ch) in text.chars().enumerate() {
        let row = pos / line_len;
        if row >= rows { break; } // не влезло в высоту — обрезаем
        let col = pos % line_len;
        // фон ячейки: выделение > юзерский фон > тема
        let bg = if is_selected(pos, sel) {
            theme.selection_bg
        } else {
            bg_fallback(el.style.background, theme)
        };
        buf.set(tx.saturating_add(col as u16), ty.saturating_add(row as u16), Cell { ch, fg, bg: Some(bg), bold, italic, underline });
    }
}

fn bg_fallback(bg: Option<Color>, theme: &Theme) -> Color {
    bg.unwrap_or(theme.background)
}

// список: элемент = строка. полоса выделения — на ВСЮ ширину (от x элемента
// до x + width), цвет из theme.selection_bg; у выбранного маркер ▪,
// у остальных отступ той же ширины, чтобы текст стоял ровной колонкой
fn draw_list(buf: &mut Buffer, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::ListData { items, selected } = &el.data else { return };
    if r.w == 0 || r.h == 0 { return; }
    let fg = el.style.color;
    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();
    for (i, item) in items.iter().enumerate() {
        if i as u16 >= r.h { break; } // не влезло в высоту — обрезаем
        let y = r.y.saturating_add(i as u16);
        let is_sel = i == *selected;
        // полоса на всю ширину строки
        let row_bg = if is_sel { theme.selection_bg } else { bg_fallback(el.style.background, theme) };
        for col in 0..r.w {
            buf.set(r.x.saturating_add(col), y, Cell { ch: ' ', fg, bg: Some(row_bg), bold, italic, underline });
        }
        // текст: паддинг 1 колонка от края полосы, обрезка по ширине
        let prefix = if is_sel { "▪ " } else { "  " };
        for (n, ch) in format!("{prefix}{item}").chars().enumerate() {
            let col = n as u16 + 1;
            if col >= r.w.saturating_sub(1) { break; }
            buf.set(r.x.saturating_add(col), y, Cell { ch, fg, bg: Some(row_bg), bold, italic, underline });
        }
    }
}

fn draw_button(buf: &mut Buffer, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::ButtonData { label } = &el.data else { return };
    draw_box_sized(buf, el, r.x, r.y, r.w, r.h, theme);

    if r.w == 0 || r.h == 0 { return; }

    let inset = content_inset(el);
    let (iw, ih) = (r.w.saturating_sub(inset.saturating_mul(2)), r.h.saturating_sub(inset.saturating_mul(2)));
    if iw == 0 || ih == 0 { return; }

    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();
    let len = label.chars().count() as u16;
    let tx = r.x.saturating_add(inset).saturating_add(iw.saturating_sub(len) / 2);
    let ty = r.y.saturating_add(inset).saturating_add(ih / 2);
    for (i, ch) in label.chars().take(iw as usize).enumerate() {
        buf.set(tx.saturating_add(i as u16), ty, Cell { ch, fg: el.style.color, bg: Some(bg_fallback(el.style.background, theme)), bold, italic, underline });
    }
}

fn draw_input(buf: &mut Buffer, app: &AppState, el: &Element, r: Rect) {
    let theme = &app.theme;
    draw_box_sized(buf, el, r.x, r.y, r.w, r.h, theme);

    let inset = content_inset(el);
    let (iw, ih) = (r.w.saturating_sub(inset.saturating_mul(2)), r.h.saturating_sub(inset.saturating_mul(2)));
    if iw == 0 || ih == 0 { return; }

    if let ElementData::InputData { placeholder, value, caret, caret_mode, .. } = &el.data {
        // value непустой ? показываем value : показываем placeholder.
        // режим 3: пустое поле не заливаем placeholder'ом — только каретка
        let empty = value.is_empty();
        let text: &str = if empty {
            if placeholder.is_empty() { "" } else { placeholder }
        } else {
            value
        };
        let fg = if empty { Color::Named(NamedColor::Muted) } else { el.style.color };
        let bold = el.style.text_style.bold();
        let italic = el.style.text_style.italic();
        let underline = el.style.text_style.underline();

        let sel = app.sel_range(el.index);
        let line_len = iw as usize;
        let rows = ih as usize; // сколько строк влезает внутри
        let (tx, ty) = (r.x.saturating_add(inset), r.y.saturating_add(inset));
        for (pos, ch) in text.chars().enumerate() {
            let row = pos / line_len;
            if row >= rows { break; }
            let col = pos % line_len;
            // фон ячейки: выделение > юзерский фон > тема
            let bg = if is_selected(pos, sel) {
                theme.selection_bg
            } else {
                bg_fallback(el.style.background, theme)
            };
            buf.set(tx.saturating_add(col as u16), ty.saturating_add(row as u16), Cell { ch, fg, bg: Some(bg), bold, italic, underline });
        }

        // каретка: инверсия ячейки под курсором (фон = цвет текста, символ = цвет
        // фона); за концом текста — блочный пробел. рисуется каждый кадр:
        // рендер пересобирает буфер целиком
        if *caret_mode != 1 && app.focused == el.index {
            let c = (*caret).min(text.chars().count());
            let (row, col) = (c / line_len, c % line_len);
            if row < rows {
                buf.set(
                    tx.saturating_add(col as u16),
                    ty.saturating_add(row as u16),
                    Cell {
                        ch: text.chars().nth(c).unwrap_or(' '), // за концом — блок-пробел
                        fg: bg_fallback(el.style.background, theme),
                        bg: Some(el.style.color),
                        bold, italic, underline,
                    },
                );
            }
        }
    }
}

fn draw_box_sized(buf: &mut Buffer, el: &Element, x: u16, y: u16, width: u16, height: u16, theme: &Theme) {
    if width == 0 || height == 0 { return; }

    // заливка фоном всей площади
    if let Some(bg) = el.style.background {
        for row in 0..height {
            for col in 0..width {
                buf.set(x.saturating_add(col), y.saturating_add(row), Cell { ch: ' ', fg: el.style.color, bg: Some(bg), ..Default::default() });
            }
        }
    }

    let border = match &el.style.border {
        Some(b) => b,
        None => return, // рамки нет - box это чистая заливка
    };
    let border_cell = Cell { ch: ' ', fg: border.color, bg: Some(bg_fallback(el.style.background, theme)), ..Default::default() };

    let right = x.saturating_add(width - 1);
    let bottom = y.saturating_add(height - 1);

    if width < 2 || height < 2 {
        if height == 1 {
            for i in 0..width {
                buf.set(x.saturating_add(i), y, Cell { ch: '─', ..border_cell });
            }
        } else if width == 1 {
            for row in 0..height {
                buf.set(x, y.saturating_add(row), Cell { ch: '│', ..border_cell });
            }
        }
        return;
    }

    for i in 0..width {
        buf.set(x.saturating_add(i), y, Cell { ch: '─', ..border_cell });
        buf.set(x.saturating_add(i), bottom, Cell { ch: '─', ..border_cell });
    }
    for row in 1..height - 1 {
        buf.set(x, y.saturating_add(row), Cell { ch: '│', ..border_cell });
        buf.set(right, y.saturating_add(row), Cell { ch: '│', ..border_cell });
    } 
    // углы: BoxData может попросить скругление. Кнопки и текст с рамкой —
    // не BoxData, поэтому matches!, а не let-else: ранний return убил бы
    // им углы совсем
    let rounded = matches!(&el.data, ElementData::BoxData { is_rounded: true });
    if rounded {
        buf.set(x, y, Cell { ch: '╭', ..border_cell });
        buf.set(right, y, Cell { ch: '╮', ..border_cell });
        buf.set(x, bottom, Cell { ch: '╰', ..border_cell });
        buf.set(right, bottom, Cell { ch: '╯', ..border_cell });
    } else {
        buf.set(x, y, Cell { ch: '┌', ..border_cell });
        buf.set(right, y, Cell { ch: '┐', ..border_cell });
        buf.set(x, bottom, Cell { ch: '└', ..border_cell });
        buf.set(right, bottom, Cell { ch: '┘', ..border_cell });
    }
}

//named через тему: юзерская палитра перекрывает дефолт. Rgb идёт как есть
fn to_ct(c: Color, theme: &Theme) -> CTColor {
    let c = match c {
        Color::Rgb(_) => c,
        Color::Named(n) => theme.color(n),
    };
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
            NamedColor::Muted => CTColor::Rgb { r: 0x4f, g: 0x5f, b: 0x76 },
        },
    }
}
