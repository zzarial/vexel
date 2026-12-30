use crate::app::AppState;
use crate::element::{CaretMode, Element, ElementData, TextSpan};
use crate::layout::{content_inset, Geometry, Placement, Rect};
use crate::text::{caret_cell, char_width, col_of, str_width};
use crate::style::{Color, NamedColor, Theme};
use super::buffer::{Buffer, Cell};
use super::dot_layer::{DotLayer, DotLayers};

pub(super) fn modal_font_available() -> bool {
    use crate::icons::{Icon, IconPack, font_has_glyph};

    const FAMILY: &str = "Vexel Demo Icons";
    const LAST: &str = "\u{e119}";
    const PACK: IconPack = IconPack::new("vexel-demo", &[Icon::new("box_br", LAST)])
        .with_font_family(FAMILY);
    PACK.resolve("box_br") == Ok(LAST) && font_has_glyph(FAMILY, LAST)
}

struct Surface<'a> {
    buffer: &'a mut Buffer,
    dots: &'a mut DotLayers,
    area: Geometry,
    visible: Geometry,
    modal: bool,
    modal_font: bool,
}

impl Surface<'_> {
    fn set(&mut self, x: u16, y: u16, cell: Cell) {
        self.set_layer(x, y, cell, None);
    }

    fn set_layer(&mut self, x: u16, y: u16, cell: Cell, layer: Option<DotLayer>) {
        let x = self.area.x.saturating_add(x);
        let y = self.area.y + i64::from(y);
        let Ok(y) = u16::try_from(y) else { return };
        // широкий чар занимает две колонки: обе должны лежать в видимой области
        if char_width(cell.ch) == 2 {
            if self.visible.contains(x, y) && self.visible.contains(x.saturating_add(1), y) {
                self.dots.remove(&(x, y));
                self.dots.remove(&(x.saturating_add(1), y));
                self.buffer.set(x, y, cell);
            }
            return;
        }
        if self.visible.contains(x, y) {
            self.buffer.set(x, y, cell);
            if let Some(layer) = layer.filter(|layer| layer.mask != 0) {
                self.dots.insert((x, y), layer);
            } else if !self.dots.is_empty() {
                self.dots.remove(&(x, y));
            }
        }
    }

    fn visible_rows(&self, y: u16, height: u16) -> std::ops::Range<u16> {
        let top = self.area.y + i64::from(y);
        let start = (self.visible.y - top).clamp(0, i64::from(height)) as u16;
        let end = (self.visible.y + i64::from(self.visible.h) - top)
            .clamp(0, i64::from(height)) as u16;
        start..end
    }
}

pub(super) fn draw_element(buffer: &mut Buffer, dots: &mut DotLayers, placement: Placement, app: &AppState, el: &Element, modal_font: bool) {
    let mut surface = Surface {
        buffer, dots, area: placement.area, visible: placement.visible,
        modal_font,
        modal: app.overlay == Some(el.index) && matches!(&el.data, ElementData::BoxData { .. }),
    };
    let buf = &mut surface;
    let r = Rect { x: 0, y: 0, w: placement.area.w, h: placement.area.h, index: el.index };
    match &el.data {
        ElementData::LabelData(_) => draw_label(buf, el, r, &app.theme),
        data @ (ElementData::CanvasData(_) | ElementData::LayeredCanvasData(_)) => {
            draw_box_sized(buf, el, 0, 0, r.w, r.h, &app.theme);
            let inset = content_inset(el);
            let padding = inset.saturating_mul(2);
            let (w, h) = (r.w.saturating_sub(padding), r.h.saturating_sub(padding));
            if w != 0 && h != 0 {
                let mut put = |x: u16, y: u16, cell: Cell, layer| {
                    let width = char_width(cell.ch);
                    if width != 0 && y < h && usize::from(x) + width <= usize::from(w) {
                        buf.set_layer(x + inset, y + inset, cell, layer);
                    }
                };
                match data {
                    ElementData::CanvasData(paint) => paint(w, h, &mut |x, y, cell| put(x, y, cell, None)),
                    ElementData::LayeredCanvasData(paint) => paint(w, h, &app.theme, &mut put),
                    _ => unreachable!(),
                }
            }
        }
        ElementData::PairData { label, value } => draw_pair(buf, el, r, &app.theme, label, value),
        ElementData::TextData(text) => draw_text_common(buf, el, text, &[], r, &app.theme, app.sel_range(el.index)),
        ElementData::RichTextData(text) => draw_text_common(buf, el, &text.text, &text.spans, r, &app.theme, app.sel_range(el.index)),
        ElementData::BoxData { .. } | ElementData::GridData { .. } => {
            draw_box_sized(buf, el, r.x, r.y, r.w, r.h, &app.theme)
        }
        ElementData::ButtonData { .. } => draw_button(buf, el, r, &app.theme),
        ElementData::InputData { .. } => draw_input(buf, app, el, r),
        ElementData::ListData { .. } => draw_list(buf, el, r, &app.theme),
    }
}

// буква внутри выделенного диапазона? правая граница не входит:
// якорь == голова (просто клик) -> выделение пустое
fn is_selected(pos: usize, sel: Option<(usize, usize)>) -> bool {
    matches!(sel, Some((start, end)) if start <= pos && pos < end)
}

fn draw_label(buf: &mut Surface<'_>, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::LabelData(text) = &el.data else { return };
    draw_text_common(buf, el, text, &[], r, theme, None); // служебный: не выделяется
}
fn draw_text_common(buf: &mut Surface<'_>, el: &Element, text: &str, spans: &[TextSpan], r: Rect, theme: &Theme, sel: Option<(usize, usize)>) {
    // нулевой размер = элементу не хватило места, рисовать нечего
    if r.w == 0 || r.h == 0 { return; }
    let (x, y) = (r.x, r.y);
    let (fg, bg) = (el.style.color, el.style.background);
    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();

    if let Some(bg) = bg {
        for row in buf.visible_rows(y, r.h) {
            for col in 0..r.w {
                buf.set(x.saturating_add(col), y.saturating_add(row), Cell { ch: ' ', fg, bg: Some(bg), bold, italic, underline, strike: false });
            }
        }
    }
    if el.style.border.is_some() {
        draw_box_sized(buf, el, x, y, r.w, r.h, theme);
    }

    let inset = content_inset(el);
    let tx = x.saturating_add(inset);
    let ty = y.saturating_add(inset);
    let width = usize::from(r.w.saturating_sub(inset.saturating_mul(2)));
    if width == 0 { return; }
    let visible = buf.visible_rows(ty, r.h.saturating_sub(inset.saturating_mul(2)));
    let mut spans = spans.iter().peekable();
    for (y, row) in visible.clone().zip(crate::text::rows(text, width).skip(visible.start.into())) {
        let mut col = 0usize;
        for (index, ch) in row.text.chars().enumerate() {
            let pos = row.start + index;
            while spans.peek().is_some_and(|span| span.range.end <= pos) {
                spans.next();
            }
            let cw = char_width(ch);
            if cw == 0 { continue; } // нулевую ширину нечем рисовать: одна ячейка = один чар
            if col + cw > width { continue; } // чар не влезает во внутреннюю ширину элемента
            let span = spans.peek().filter(|span| span.range.contains(&pos));
            let bg = if is_selected(pos, sel) {
                theme.selection_bg
            } else {
                bg_fallback(span.and_then(|span| span.background).or(el.style.background), theme)
            };
            buf.set(tx.saturating_add(col as u16), ty.saturating_add(y), Cell {
                ch,
                fg: span.and_then(|span| span.color).unwrap_or(fg),
                bg: Some(bg),
                bold: bold || span.is_some_and(|span| span.style.bold()),
                italic: italic || span.is_some_and(|span| span.style.italic()),
                underline: underline || span.is_some_and(|span| span.style.underline()),
                strike: span.is_some_and(|span| span.strike),
            });
            col += cw;
        }
    }
}

fn bg_fallback(bg: Option<Color>, theme: &Theme) -> Color {
    bg.unwrap_or(theme.background)
}

fn draw_pair(buf: &mut Surface<'_>, el: &Element, r: Rect, theme: &Theme, label: &str, value: &str) {
    draw_box_sized(buf, el, r.x, r.y, r.w, r.h, theme);
    let inset = content_inset(el);
    let padding = inset.saturating_mul(2);
    let width = usize::from(r.w.saturating_sub(padding));
    if width == 0 || r.h <= padding {
        return;
    }

    let right_width = str_width(value).min(width);
    let right_start = width - right_width;
    let left_width = if right_width == 0 { width } else { right_start.saturating_sub(1) };
    let cell = Cell {
        fg: el.style.color,
        bg: Some(bg_fallback(el.style.background, theme)),
        bold: el.style.text_style.bold(),
        italic: el.style.text_style.italic(),
        underline: el.style.text_style.underline(),
        ..Default::default()
    };
    let y = r.y + inset;
    let x = r.x + inset;
    let mut col = 0usize;
    for ch in label.chars() {
        let cw = char_width(ch);
        if cw == 0 { continue; }
        if col + cw > left_width { break; }
        buf.set(x + col as u16, y, Cell { ch, ..cell });
        col += cw;
    }
    let mut col = right_start;
    for ch in value.chars() {
        let cw = char_width(ch);
        if cw == 0 { continue; }
        if col + cw > width { break; }
        buf.set(x + col as u16, y, Cell { ch, ..cell });
        col += cw;
    }
}

// список: элемент = строка. полоса выделения — на ВСЮ ширину (от x элемента
// до x + width), цвет из theme.selection_bg; у выбранного маркер ▪,
// у остальных отступ той же ширины, чтобы текст стоял ровной колонкой
fn draw_list(buf: &mut Surface<'_>, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::ListData { items, selected } = &el.data else { return };
    if r.w == 0 || r.h == 0 { return; }
    let fg = el.style.color;
    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();
    let rows = buf.visible_rows(r.y, r.h);
    for (i, item) in items.iter().enumerate().skip(usize::from(rows.start)).take(rows.len()) {
        let y = r.y.saturating_add(i as u16);
        let is_sel = i == *selected;
        // полоса на всю ширину строки
        let row_bg = if is_sel { theme.selection_bg } else { bg_fallback(el.style.background, theme) };
        for col in 0..r.w {
            buf.set(r.x.saturating_add(col), y, Cell { ch: ' ', fg, bg: Some(row_bg), bold, italic, underline, strike: false });
        }
        // текст: паддинг 1 колонка от края полосы, обрезка по ширине
        let prefix = if is_sel { "▪ " } else { "  " };
        let mut col = 1u16;
        for ch in prefix.chars().chain(item.chars()) {
            let cw = char_width(ch);
            if cw == 0 { continue; }
            if col.saturating_add(cw as u16) > r.w.saturating_sub(1) { break; }
            buf.set(r.x.saturating_add(col), y, Cell { ch, fg, bg: Some(row_bg), bold, italic, underline, strike: false });
            col += cw as u16;
        }
    }
}

fn draw_button(buf: &mut Surface<'_>, el: &Element, r: Rect, theme: &Theme) {
    let ElementData::ButtonData { label } = &el.data else { return };
    draw_box_sized(buf, el, r.x, r.y, r.w, r.h, theme);

    if r.w == 0 || r.h == 0 { return; }

    let inset = content_inset(el);
    let (iw, ih) = (r.w.saturating_sub(inset.saturating_mul(2)), r.h.saturating_sub(inset.saturating_mul(2)));
    if iw == 0 || ih == 0 { return; }

    let bold = el.style.text_style.bold();
    let italic = el.style.text_style.italic();
    let underline = el.style.text_style.underline();
    let len = str_width(label) as u16;
    let tx = r.x.saturating_add(inset).saturating_add(iw.saturating_sub(len) / 2);
    let ty = r.y.saturating_add(inset).saturating_add(ih / 2);
    let mut col = 0u16;
    for ch in label.chars() {
        let cw = char_width(ch) as u16;
        if cw == 0 { continue; }
        if col + cw > iw { break; }
        buf.set(tx.saturating_add(col), ty, Cell { ch, fg: el.style.color, bg: Some(bg_fallback(el.style.background, theme)), bold, italic, underline, strike: false });
        col += cw;
    }
}

fn draw_input(buf: &mut Surface<'_>, app: &AppState, el: &Element, r: Rect) {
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
        let (tx, ty) = (r.x.saturating_add(inset), r.y.saturating_add(inset));
        let visible = buf.visible_rows(ty, ih);
        let lines: Vec<_> = crate::text::hard_rows(text, line_len).collect();
        for (y, row) in visible.clone().zip(lines.iter().skip(usize::from(visible.start))) {
            let mut col = 0usize;
            for (index, ch) in row.text.chars().enumerate() {
                let cw = char_width(ch);
                if cw == 0 { continue; }
                if col + cw > line_len { continue; } // чар не влезает: узкий сосед после него может влезть
                let pos = row.start + index;
                let bg = if is_selected(pos, sel) {
                    theme.selection_bg
                } else {
                    bg_fallback(el.style.background, theme)
                };
                buf.set(tx.saturating_add(col as u16), ty.saturating_add(y as u16), Cell { ch, fg, bg: Some(bg), bold, italic, underline, strike: false });
                col += cw;
            }
        }

        // каретка: инверсия ячейки под курсором (фон = цвет текста, символ = цвет
        // фона); за концом текста — блочный пробел. рисуется каждый кадр:
        // рендер пересобирает буфер целиком
        if *caret_mode != CaretMode::Hidden && app.focused == el.index {
            let c = (*caret).min(value.chars().count());
            let (mut row, mut col) = caret_cell(&lines, c);
            let mut caret_ch = text.chars().nth(c).unwrap_or(' '); // за концом — блок-пробел
            if char_width(caret_ch) == 0 {
                // control/ZWJ не печатаются сыром: блок-пробел, \n — конец предыдущего ряда
                if caret_ch == '\n' && row > 0 {
                    row -= 1;
                    col = col_of(lines[row].text, lines[row].len);
                }
                caret_ch = ' ';
            }
            // за концом полного ряда: инвертируем последний символ ряда целиком,
            // блок-пробел попал бы в его правую половину и стёр символ
            if col >= line_len {
                let last = &lines[row];
                caret_ch = last.text.chars().next_back().unwrap_or(' ');
                col = col_of(last.text, last.len.saturating_sub(1)).min(line_len - 1);
            }
            if row < ih as usize && col + char_width(caret_ch) <= line_len {
                buf.set(
                    tx.saturating_add(col as u16),
                    ty.saturating_add(row as u16),
                    Cell {
                        ch: caret_ch,
                        fg: bg_fallback(el.style.background, theme),
                        bg: Some(el.style.color),
                        bold, italic, underline,
                        strike: false,
                    },
                );
            }
        }
    }
}

fn draw_box_sized(buf: &mut Surface<'_>, el: &Element, x: u16, y: u16, width: u16, height: u16, theme: &Theme) {
    if width == 0 || height == 0 { return; }

    if let Some(bg) = el.style.background.or(buf.modal.then_some(theme.background)) {
        for row in buf.visible_rows(y, height) {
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
            for row in buf.visible_rows(y, height) {
                buf.set(x, y.saturating_add(row), Cell { ch: '│', ..border_cell });
            }
        }
        return;
    }

    let rounded = matches!(&el.data, ElementData::BoxData { is_rounded: true });
    let [top, right_side, bottom_side, left, tl, tr, bl, br] = if buf.modal && buf.modal_font {
        ['\u{e112}', '\u{e113}', '\u{e114}', '\u{e115}',
         '\u{e116}', '\u{e117}', '\u{e118}', '\u{e119}']
    } else if buf.modal {
        ['▔', '▕', '▁', '▏', '\u{1fb7d}', '\u{1fb7e}', '\u{1fb7c}', '\u{1fb7f}']
    } else if rounded {
        ['─', '│', '─', '│', '╭', '╮', '╰', '╯']
    } else {
        ['─', '│', '─', '│', '┌', '┐', '└', '┘']
    };
    for i in 1..width - 1 {
        buf.set(x.saturating_add(i), y, Cell { ch: top, ..border_cell });
        buf.set(x.saturating_add(i), bottom, Cell { ch: bottom_side, ..border_cell });
    }
    for row in buf.visible_rows(y, height - 1).filter(|&row| row > 0) {
        buf.set(x, y.saturating_add(row), Cell { ch: left, ..border_cell });
        buf.set(right, y.saturating_add(row), Cell { ch: right_side, ..border_cell });
    }
    for (x, y, ch) in [(x, y, tl), (right, y, tr), (x, bottom, bl), (right, bottom, br)] {
        buf.set(x, y, Cell { ch, ..border_cell });
    }
}
