use vexel::{Color, Element, NamedColor, RichText, Style, render::Cell, str_width};

use super::inline;

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone)]
pub(super) struct Table {
    align: Vec<Align>,
    rows: Vec<Vec<RichText>>,
}

impl Table {
    pub fn parse(header: &str, separator: &str) -> Option<Self> {
        let (header, header_pipe) = cells(header);
        let (separator, separator_pipe) = cells(separator);
        if header.is_empty() || header.len() != separator.len() || !(header_pipe || separator_pipe)
        {
            return None;
        }
        let align = separator
            .into_iter()
            .map(|cell| {
                let left = cell.starts_with(':');
                let right = cell.ends_with(':');
                let dashes = cell.trim_matches(':');
                if dashes.is_empty()
                    || !dashes.bytes().all(|b| b == b'-')
                    || cell.len() != dashes.len() + usize::from(left) + usize::from(right)
                {
                    return None;
                }
                Some(match (left, right) {
                    (true, true) => Align::Center,
                    (false, true) => Align::Right,
                    _ => Align::Left,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            align,
            rows: vec![header.into_iter().map(parse_cell).collect()],
        })
    }

    pub fn push(&mut self, line: &str) {
        let mut row: Vec<_> = cells(line)
            .0
            .into_iter()
            .take(self.align.len())
            .map(parse_cell)
            .collect();
        row.resize_with(self.align.len(), RichText::default);
        self.rows.push(row);
    }

    pub fn element(self, id: &str) -> Element {
        let preferred: Vec<_> = (0..self.align.len())
            .map(|col| {
                self.rows
                    .iter()
                    .map(|row| str_width(&row[col].text))
                    .max()
                    .unwrap_or(0)
                    .max(1)
            })
            .collect();
        let style = Style {
            height: Some((2 * self.rows.len() - 1).min(u16::MAX as usize) as u16),
            ..Style::default()
        };
        Element::canvas(id, style, move |w, h, put| {
            let columns = preferred.len().min((usize::from(w) + 1) / 2);
            if columns == 0 {
                return;
            }
            let gap = if usize::from(w) >= columns * 4 { 2 } else { 1 };
            let available = usize::from(w) - gap * (columns - 1);
            let share = available / columns;
            let preferred = &preferred[..columns];
            let mut spare = available - preferred.iter().map(|&n| n.min(share)).sum::<usize>();
            let mut x = 0;
            let line = Cell {
                fg: Color::Named(NamedColor::Outline),
                ..Cell::default()
            };
            for (col, &natural) in preferred.iter().enumerate() {
                let base = natural.min(share);
                let extra = spare.min(natural - base);
                let width = base + extra;
                spare -= extra;
                for y in 0..h {
                    if y % 2 == 1 {
                        for offset in 0..width {
                            put((x + offset) as u16, y, Cell { ch: '─', ..line });
                        }
                        continue;
                    }
                    let row = usize::from(y / 2);
                    let Some(cell) = self.rows.get(row).map(|row| &row[col]) else {
                        break;
                    };
                    let len = str_width(&cell.text);
                    let padding = width.saturating_sub(len);
                    let start = match self.align[col] {
                        Align::Left => 0,
                        Align::Center => padding / 2,
                        Align::Right => padding,
                    };
                    let mut offset = start;
                    let mut spans = cell.spans.iter().peekable();
                    for (index, ch) in cell.text.chars().enumerate() {
                        let size = str_width(ch.encode_utf8(&mut [0; 4]));
                        if offset + size > width - usize::from(len > width) {
                            put((x + offset) as u16, y, Cell { ch: '…', ..line });
                            break;
                        }
                        if size == 0 {
                            continue;
                        }
                        while spans.peek().is_some_and(|span| span.range.end <= index) {
                            spans.next();
                        }
                        let span = spans.peek().filter(|span| span.range.contains(&index));
                        put(
                            (x + offset) as u16,
                            y,
                            Cell {
                                ch,
                                fg: span.and_then(|span| span.color).unwrap_or(Color::Named(
                                    if y == 0 {
                                        NamedColor::Warning
                                    } else {
                                        NamedColor::Text
                                    },
                                )),
                                bold: y == 0 || span.is_some_and(|span| span.style.bold()),
                                italic: span.is_some_and(|span| span.style.italic()),
                                underline: span.is_some_and(|span| span.style.underline()),
                                strike: span.is_some_and(|span| span.strike),
                                ..Cell::default()
                            },
                        );
                        offset += size;
                    }
                }
                x += width + gap;
            }
        })
    }
}

fn cells(line: &str) -> (Vec<&str>, bool) {
    let line = line.trim();
    let mut cells = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (i, byte) in line.bytes().enumerate() {
        if byte == b'|' && !escaped {
            cells.push(line[start..i].trim());
            start = i + 1;
        }
        escaped = byte == b'\\' && !escaped;
    }
    let pipe = start != 0;
    if start < line.len() {
        cells.push(line[start..].trim());
    }
    if line.starts_with('|') {
        cells.remove(0);
    }
    (cells, pipe)
}

fn parse_cell(source: &str) -> RichText {
    // An escaped pipe is literal even inside a code span in a table.
    inline::parse(&source.replace("\\|", "|"))
}
