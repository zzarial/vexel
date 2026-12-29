use std::{cell::RefCell, rc::Rc};

use vexel::{
    Color, Element, ElementCode, Event, FocusMode, NamedColor, Style, render::Cell, str_width,
};

use super::{
    BuildContext, Component,
    panels::{fields, fields_with_optional},
};

struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    order: Option<(usize, bool)>,
}

impl Table {
    fn widths(&self, width: u16) -> Vec<u16> {
        let count = self
            .headers
            .len()
            .min(((usize::from(width) + 1) / 9).max(1));
        let cell_space = width - (count as u16 - 1);
        let base = cell_space / count as u16;
        let extra = cell_space % count as u16;
        (0..count)
            .map(|index| base + u16::from(index < usize::from(extra)))
            .collect()
    }

    fn sort(&mut self, column: usize) {
        let ascending = self.order != Some((column, true));
        self.order = Some((column, ascending));
        let number = |value: &str| value.parse::<f64>().ok().filter(|n| n.is_finite());
        if self.rows.iter().all(|row| number(&row[column]).is_some()) {
            self.rows.sort_by(|a, b| {
                let order = number(&a[column]).partial_cmp(&number(&b[column])).unwrap();
                if ascending { order } else { order.reverse() }
            });
        } else {
            self.rows.sort_by(|a, b| {
                let order = a[column].to_lowercase().cmp(&b[column].to_lowercase());
                if ascending { order } else { order.reverse() }
            });
        }
    }
}

pub(super) fn table(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [columns, rows] = fields(component, ["columns", "rows"])?;
    let headers: Vec<_> = columns
        .split(';')
        .map(str::trim)
        .map(str::to_owned)
        .collect();
    let rows = matrix(rows);
    if headers.iter().any(String::is_empty) || rows.iter().any(|row| row.len() != headers.len()) {
        return Err(
            "table: каждой колонке нужна подпись, а каждой строке — ячейка для каждой колонки"
                .into(),
        );
    }
    let height = height(rows.len(), "table")?;
    let table = Rc::new(RefCell::new(Table {
        headers,
        rows: rows
            .into_iter()
            .map(|row| row.into_iter().map(str::to_owned).collect())
            .collect(),
        order: None,
    }));
    g.app
        .push_child(Element::container(&g.id_for(""), Style::default()));
    let surface = Some(Color::Named(NamedColor::Surface));
    let mut header = Element::canvas(
        &g.id_for("header"),
        Style {
            height: Some(1),
            background: surface,
            ..Style::default()
        },
        {
            let table = table.clone();
            move |w, _, put| {
                let table = table.borrow();
                let mut x = 0;
                for (column, width) in table.widths(w).into_iter().enumerate() {
                    let arrow = table
                        .order
                        .filter(|&(index, _)| index == column)
                        .map(|(_, ascending)| if ascending { '↑' } else { '↓' });
                    let label_width = width.saturating_sub(u16::from(arrow.is_some()));
                    let cell = Cell {
                        fg: Color::Named(NamedColor::Text),
                        bg: surface,
                        bold: true,
                        ..Cell::default()
                    };
                    paint_text(put, x, 0, label_width, &table.headers[column], cell);
                    if let Some(ch) = arrow {
                        put(x + width - 1, 0, Cell { ch, ..cell });
                    }
                    x = x.saturating_add(width).saturating_add(1);
                }
            }
        },
    );
    header.focus_mode = FocusMode::Click;
    header.code = Some(ElementCode {
        on_pointer: Some(Rc::new({
            let table = table.clone();
            move |event, app, rect| {
                let Event::Click { x, .. } = event else {
                    return;
                };
                let mut x = x.saturating_sub(rect.x);
                let widths = table.borrow().widths(rect.w);
                for (column, width) in widths.into_iter().enumerate() {
                    if x == width {
                        return;
                    }
                    if x < width {
                        table.borrow_mut().sort(column);
                        app.dirty = true;
                        return;
                    }
                    x -= width + 1;
                }
            }
        })),
        ..Default::default()
    });
    g.app.push_child(header);
    g.app.push_sibling(Element::canvas(
        &g.id_for("rows"),
        Style {
            height: Some(height),
            ..Style::default()
        },
        move |w, h, put| {
            let table = table.borrow();
            let widths = table.widths(w);
            for (y, row) in table.rows.iter().take(usize::from(h)).enumerate() {
                let cell = Cell {
                    fg: Color::Named(NamedColor::Text),
                    ..Cell::default()
                };
                let mut x = 0;
                for (value, &width) in row.iter().zip(&widths) {
                    paint_text(put, x, y as u16, width, value, cell);
                    x = x.saturating_add(width).saturating_add(1);
                }
            }
        },
    ));
    Ok(())
}

pub(super) fn heatmap(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [values, columns, rows] =
        fields_with_optional(component, ["values", "columns", "rows"], 1)?;
    let values = matrix(values)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|value| {
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && *n >= 0.0)
                        .ok_or("heatmap.values: ожидаю конечные неотрицательные числа")
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count = values[0].len();
    let columns = labels(columns, count)?;
    let rows = labels(rows, values.len())?;
    if values.iter().any(|row| row.len() != count) {
        return Err("heatmap: в строках должно быть одинаковое число значений".into());
    }
    let height = height(values.len() + usize::from(!columns.is_empty()), "heatmap")?;
    let max = values.iter().flatten().copied().fold(0.0, f64::max);
    let label_width = rows.iter().map(|label| str_width(label)).max().unwrap_or(0);
    g.app.push_child(Element::canvas(
        &g.id_for(""),
        Style {
            height: Some(height),
            ..Style::default()
        },
        move |w, h, put| {
            let w = usize::from(w);
            let left = if label_width == 0 {
                0
            } else {
                (label_width + 1).min(w / 3)
            };
            let span = w - left;
            let cell_width = (span / count).max(1);
            let display = count.min(span / cell_width);
            let bins = (0..display)
                .map(|column| (column * count / display)..((column + 1) * count / display));
            let label = Cell {
                fg: Color::Named(NamedColor::Muted),
                ..Cell::default()
            };
            let first_row = u16::from(!columns.is_empty());
            for (column, range) in bins.clone().enumerate().filter(|_| !columns.is_empty()) {
                let name = if range.len() == 1 {
                    &columns[range.start]
                } else {
                    "…"
                };
                paint_text(
                    put,
                    (left + column * cell_width) as u16,
                    0,
                    cell_width as u16,
                    name,
                    label,
                );
            }
            for (row, values) in values
                .iter()
                .take(usize::from(h.saturating_sub(first_row)))
                .enumerate()
            {
                let y = row as u16 + first_row;
                if let Some(name) = rows.get(row) {
                    paint_text(put, 0, y, left.saturating_sub(1) as u16, name, label);
                }
                for (column, range) in bins.clone().enumerate() {
                    let value = values[range].iter().copied().fold(0.0, f64::max);
                    let strength = if max == 0.0 {
                        0
                    } else {
                        (value / max * 4.0).ceil() as usize
                    };
                    let ch = ['·', '░', '▒', '▓', '█'][strength];
                    let fg = Color::Named(if strength == 0 {
                        NamedColor::Muted
                    } else {
                        NamedColor::Accent
                    });
                    let start = left + column * cell_width;
                    for x in start..start + cell_width.saturating_sub(1).max(1) {
                        put(
                            x as u16,
                            y,
                            Cell {
                                ch,
                                fg,
                                ..Cell::default()
                            },
                        );
                    }
                }
            }
        },
    ));
    Ok(())
}

fn matrix(text: &str) -> Vec<Vec<&str>> {
    text.split('|')
        .map(|row| row.split(';').map(str::trim).collect())
        .collect()
}

fn labels(text: &str, expected: usize) -> Result<Vec<String>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let labels: Vec<_> = text.split(';').map(str::trim).map(str::to_owned).collect();
    if labels.len() != expected || labels.iter().any(String::is_empty) {
        return Err("heatmap: число непустых подписей должно совпадать с размером матрицы".into());
    }
    Ok(labels)
}

fn height(rows: usize, widget: &str) -> Result<u16, String> {
    rows.try_into()
        .map_err(|_| format!("{widget}: слишком много строк"))
}

fn paint_text(
    put: &mut dyn FnMut(u16, u16, Cell),
    x: u16,
    y: u16,
    width: u16,
    text: &str,
    cell: Cell,
) {
    let truncate = str_width(text) > usize::from(width);
    let limit = width.saturating_sub(u16::from(truncate));
    let mut col = 0;
    for ch in text.chars() {
        let step = str_width(ch.encode_utf8(&mut [0; 4])) as u16;
        if step > limit - col {
            break;
        }
        if step == 0 {
            continue;
        }
        put(x + col, y, Cell { ch, ..cell });
        col += step;
    }
    if truncate && width != 0 {
        put(x + col, y, Cell { ch: '…', ..cell });
    }
}
