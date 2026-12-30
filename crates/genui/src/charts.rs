use std::{f64::consts::TAU, rc::Rc};

use vexel::{
    AppState, Color, Element, ElementData, NamedColor, Rgb, Style, Theme,
    render::{Cell, DotLayer},
    str_width,
};

use super::{
    BuildContext, Component, Expression, Registry,
    panels::{fields, fields_with_optional},
};

const COLORS: [NamedColor; 6] = [
    NamedColor::Accent,
    NamedColor::Success,
    NamedColor::Warning,
    NamedColor::BrightMagenta,
    NamedColor::BrightBlue,
    NamedColor::Danger,
];
#[derive(Clone, Debug)]
pub enum Chart {
    Line(Vec<(f64, f64)>),
    Scatter(Vec<(f64, f64)>),
    Histogram(Vec<f64>),
    HistogramWithTicks {
        values: Vec<f64>,
        ticks: Vec<f64>,
    },
    Function {
        expression: Expression,
        x: (f64, f64),
        y: Option<(f64, f64)>,
    },
    Donut(Vec<f64>),
    Gauge(f64),
    Progress(f64),
    Gantt(Vec<(String, f64, f64)>),
    Graph {
        nodes: Vec<Node>,
        edges: Vec<(usize, usize)>,
        directed: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Node {
    pub label: String,
    /// Position within the plot, from 0 to 100 on each axis.
    pub x: u8,
    pub y: u8,
    pub decision: bool,
}

/// Replaces chart data while retaining the element's layout and style.
pub fn set_chart(app: &mut AppState, id: &str, chart: Chart) -> bool {
    let Some(index) = app.find_id(id) else {
        return false;
    };
    if !matches!(
        &app.elements[index].data,
        ElementData::CanvasData(_) | ElementData::LayeredCanvasData(_)
    ) {
        return false;
    }
    app.elements[index].data = chart_data(chart);
    app.dirty = true;
    true
}

pub(super) fn register(registry: &mut Registry) {
    for (name, builder) in [
        ("line", line as super::Builder),
        ("scatter", scatter),
        ("function", function),
        ("histogram", histogram),
        ("donut", donut),
        ("gauge", gauge),
        ("progress", progress),
        ("gantt", gantt),
        ("graph", graph),
        ("flowchart", graph),
    ] {
        registry.insert(name, builder);
    }
}

fn line(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [points] = fields(component, ["points"])?;
    mount(g, Chart::Line(parse_points(points)?), 8);
    Ok(())
}

fn scatter(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [points] = fields(component, ["points"])?;
    mount(g, Chart::Scatter(parse_points(points)?), 8);
    Ok(())
}

fn histogram(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [values, ticks] = fields_with_optional(component, ["values", "yticks"], 1)?;
    let values = nonnegative(values)?;
    let chart = if ticks.is_empty() {
        Chart::Histogram(values)
    } else {
        let ticks = nonnegative(ticks)?;
        if ticks.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err("histogram.yticks: отметки должны идти по возрастанию".into());
        }
        Chart::HistogramWithTicks { values, ticks }
    };
    mount(g, chart, 8);
    Ok(())
}

fn function(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [expr, xmin, xmax, ymin, ymax] =
        fields_with_optional(component, ["expr", "xmin", "xmax", "ymin", "ymax"], 3)?;
    let range = |a, b| -> Result<(f64, f64), String> {
        let (a, b) = (number(a)?, number(b)?);
        if a < b {
            Ok((a, b))
        } else {
            Err("function: минимум должен быть меньше максимума".into())
        }
    };
    let x = range(xmin, xmax)?;
    let y = if ymin.is_empty() && ymax.is_empty() {
        None
    } else {
        Some(range(ymin, ymax)?)
    };
    mount(
        g,
        Chart::Function {
            expression: Expression::parse(expr)?,
            x,
            y,
        },
        9,
    );
    Ok(())
}

fn donut(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [values] = fields(component, ["values"])?;
    let values = nonnegative(values)?;
    if values.iter().all(|&value| value == 0.0) {
        return Err("donut.values: нужен хотя бы один положительный сектор".into());
    }
    mount(g, Chart::Donut(values), 7);
    Ok(())
}

fn gauge(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [value] = fields(component, ["value"])?;
    let value = number(value)?;
    if !(0.0..=100.0).contains(&value) {
        return Err("gauge.value: ожидаю процент от 0 до 100".into());
    }
    mount(g, Chart::Gauge(value), 7);
    Ok(())
}

fn progress(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [value, max] = fields(component, ["value", "max"])?;
    let (value, max) = (number(value)?, number(max)?);
    if max <= 0.0 || !(0.0..=max).contains(&value) {
        return Err("progress: ожидаю 0 ≤ value ≤ max и max > 0".into());
    }
    mount(g, Chart::Progress(value / max), 1);
    Ok(())
}

fn gantt(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [tasks] = fields(component, ["tasks"])?;
    let tasks = tasks
        .split('|')
        .map(|task| {
            let mut parts = task.rsplitn(3, ',').map(str::trim);
            let (Some(end), Some(start), Some(label)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err("gantt.tasks: ожидаю Название,начало,конец".into());
            };
            let (start, end) = (number(start)?, number(end)?);
            if start >= end || label.is_empty() {
                return Err("gantt.tasks: нужна подпись и начало раньше конца".into());
            }
            Ok((label.to_owned(), start, end))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let height = u16::try_from(tasks.len()).map_err(|_| "gantt.tasks: слишком много задач")?;
    mount(g, Chart::Gantt(tasks), height);
    Ok(())
}

fn graph(g: &mut BuildContext<'_>, component: &Component) -> Result<(), String> {
    let [nodes, edges] = fields(component, ["nodes", "edges"])?;
    let mut ids = Vec::new();
    let mut parsed = Vec::new();
    for node in nodes.split('|') {
        let mut fields = node.splitn(4, ',').map(str::trim);
        let (Some(id), Some(x), Some(y), Some(label)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("graph.nodes: ожидаю id,x,y,подпись".into());
        };
        let coord = |value: &str| {
            value
                .parse::<u8>()
                .ok()
                .filter(|&v| v <= 100)
                .ok_or("graph.nodes: координаты должны быть от 0 до 100")
        };
        let (x, y) = (coord(x)?, coord(y)?);
        let decision = label.starts_with('?');
        let label = label.trim_start_matches('?').trim();
        if id.is_empty() || ids.contains(&id) || label.is_empty() {
            return Err("graph.nodes: нужны уникальные id и непустые подписи".into());
        }
        ids.push(id);
        parsed.push(Node {
            label: label.to_owned(),
            x,
            y,
            decision,
        });
    }
    let edges = edges
        .split('|')
        .map(|edge| {
            let (a, b) = edge
                .split_once(',')
                .ok_or("graph.edges: ожидаю исходный,целевой")?;
            let find = |id: &str| {
                ids.iter()
                    .position(|&node| node == id.trim())
                    .ok_or("graph.edges: неизвестный узел")
            };
            let (a, b) = (find(a)?, find(b)?);
            if a == b {
                return Err("graph.edges: петли не поддерживаются");
            }
            Ok((a, b))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let directed = component.data.useplate() == "flowchart";
    mount(
        g,
        Chart::Graph {
            nodes: parsed,
            edges,
            directed,
        },
        10,
    );
    Ok(())
}

fn number(value: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.abs() <= 1e100)
        .ok_or_else(|| format!("некорректное число {value:?}"))
}

fn nonnegative(text: &str) -> Result<Vec<f64>, String> {
    text.split(',')
        .map(|value| {
            let value = number(value)?;
            if value < 0.0 {
                return Err("значения должны быть неотрицательными".into());
            }
            Ok(value)
        })
        .collect()
}

fn parse_points(text: &str) -> Result<Vec<(f64, f64)>, String> {
    text.split('|')
        .map(|point| {
            let (x, y) = point.split_once(',').ok_or("points: ожидаю x,y")?;
            Ok((number(x)?, number(y)?))
        })
        .collect()
}

fn mount(g: &mut BuildContext<'_>, chart: Chart, height: u16) {
    let mut element = Element::container(
        &g.id_for(""),
        Style {
            height: Some(height),
            ..Default::default()
        },
    );
    element.data = chart_data(chart);
    g.app.push_child(element);
}

fn chart_data(chart: Chart) -> ElementData {
    match chart {
        Chart::Function { expression, x, y } => {
            ElementData::LayeredCanvasData(Rc::new(move |w, h, theme, put| {
                let color = function_color(theme);
                function_plot(w, h, &expression, x, y, color, put);
            }))
        }
        other => ElementData::CanvasData(painter(other)),
    }
}

fn function_color(theme: &Theme) -> Rgb {
    match theme.color(NamedColor::Accent) {
        Color::Named(NamedColor::BrightCyan) => Rgb {
            r: 68,
            g: 157,
            b: 171,
        },
        Color::Named(NamedColor::Cyan) => Rgb {
            r: 0,
            g: 112,
            b: 132,
        },
        color => theme.resolved_rgb(color),
    }
}

fn painter(chart: Chart) -> vexel::Paint {
    Rc::new(move |w, h, put| match &chart {
        Chart::Line(points) => cartesian(w, h, points, true, put),
        Chart::Scatter(points) => cartesian(w, h, points, false, put),
        Chart::Histogram(values) => bars(w, h, values, &[], put),
        Chart::HistogramWithTicks { values, ticks } => bars(w, h, values, ticks, put),
        Chart::Function { .. } => unreachable!("function charts use layered paint"),
        Chart::Donut(values) => ring(w, h, values, &COLORS, put),
        Chart::Gauge(value) => {
            let value = if value.is_finite() {
                value.clamp(0.0, 100.0)
            } else {
                0.0
            };
            ring(
                w,
                h,
                &[value, 100.0 - value],
                &[COLORS[1], NamedColor::Muted],
                put,
            );
            let text = format!("{value:.0}%");
            let x = w.saturating_sub(text.len() as u16) / 2;
            caption(&text, x, h / 2, w, NamedColor::Text, put);
        }
        Chart::Progress(value) => {
            let blocks = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];
            let mut amount = (value.clamp(0.0, 1.0) * f64::from(w) * 8.0).round() as usize;
            for x in 0..w {
                let (ch, color) = if amount == 0 {
                    ('░', NamedColor::Muted)
                } else {
                    (blocks[amount.min(8)], COLORS[1])
                };
                put(x, 0, colored(ch, color));
                amount = amount.saturating_sub(8);
            }
        }
        Chart::Gantt(tasks) => timeline(w, h, tasks, put),
        Chart::Graph {
            nodes,
            edges,
            directed,
        } => network(w, h, nodes, edges, *directed, put),
    })
}

const BRAILLE_DOTS: [[u8; 2]; 4] = [[0, 3], [1, 4], [2, 5], [6, 7]];

fn braille(mask: u8) -> char {
    char::from_u32(0x2800 + u32::from(mask)).unwrap()
}

struct Raster {
    w: u16,
    h: u16,
    cells: Vec<(u8, NamedColor)>,
}

impl Raster {
    fn new(w: u16, h: u16) -> Self {
        Self {
            w,
            h,
            cells: vec![(0, NamedColor::Muted); usize::from(w) * usize::from(h)],
        }
    }

    fn dot(&mut self, x: i32, y: i32, color: NamedColor) {
        if x < 0 || y < 0 || x >= i32::from(self.w) * 2 || y >= i32::from(self.h) * 4 {
            return;
        }
        let cell = &mut self.cells[y as usize / 4 * usize::from(self.w) + x as usize / 2];
        cell.0 |= 1 << BRAILLE_DOTS[y as usize % 4][x as usize % 2];
        cell.1 = color;
    }

    fn line(&mut self, (mut x, mut y): (i32, i32), (end_x, end_y): (i32, i32), color: NamedColor) {
        let (dx, dy) = ((end_x - x).abs(), -(end_y - y).abs());
        let (sx, sy) = ((end_x - x).signum(), (end_y - y).signum());
        let mut error = dx + dy;
        loop {
            self.dot(x, y, color);
            if (x, y) == (end_x, end_y) {
                break;
            }
            let twice = error * 2;
            if twice >= dy {
                error += dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    fn axes(&mut self, x: i32, y: i32) {
        // A terminal cell has one foreground; only axis dots belong in axis cells.
        let width = usize::from(self.w);
        for row in self.cells.chunks_exact_mut(width) {
            row[x as usize / 2].0 = 0;
        }
        let start = y as usize / 4 * width;
        self.cells[start..start + width].fill((0, NamedColor::Muted));
        let (right, bottom) = (i32::from(self.w) * 2 - 1, i32::from(self.h) * 4 - 1);
        self.line((x, 0), (x, bottom), NamedColor::Muted);
        self.line((0, y), (right, y), NamedColor::Muted);
    }

    fn paint_layers(
        self,
        axis_x: i32,
        axis_y: i32,
        curve: Rgb,
        put: &mut dyn FnMut(u16, u16, Cell, Option<DotLayer>),
    ) {
        let vertical = BRAILLE_DOTS
            .iter()
            .fold(0, |mask, row| mask | (1 << row[axis_x as usize % 2]));
        let horizontal = BRAILLE_DOTS[axis_y as usize % 4]
            .iter()
            .fold(0, |mask, dot| mask | (1 << dot));
        let width = usize::from(self.w);
        for (i, (plot, _)) in self.cells.into_iter().enumerate() {
            let (x, y) = (i % width, i / width);
            let axes = if x == axis_x as usize / 2 {
                vertical
            } else {
                0
            } | if y == axis_y as usize / 4 {
                horizontal
            } else {
                0
            };
            if axes == 0 && plot == 0 {
                continue;
            }
            let (cell, layer) = if axes == 0 {
                (
                    Cell {
                        ch: braille(plot),
                        fg: Color::Rgb(curve),
                        ..Cell::default()
                    },
                    None,
                )
            } else {
                let extra = plot & !axes;
                (
                    colored(braille(axes), NamedColor::Muted),
                    (extra != 0).then_some(DotLayer {
                        mask: extra,
                        color: curve,
                    }),
                )
            };
            put(x as u16, y as u16, cell, layer);
        }
    }

    fn paint(self, put: &mut dyn FnMut(u16, u16, Cell)) {
        for (index, (mask, color)) in self.cells.into_iter().enumerate() {
            if mask == 0 {
                continue;
            }
            let ch = braille(mask);
            let w = usize::from(self.w);
            put((index % w) as u16, (index / w) as u16, colored(ch, color));
        }
    }
}

fn colored(ch: char, color: NamedColor) -> Cell {
    Cell {
        ch,
        fg: Color::Named(color),
        ..Cell::default()
    }
}

fn limits(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

fn unit(value: f64, (lo, hi): (f64, f64)) -> f64 {
    if lo == hi {
        return 0.5;
    }
    ((value - lo) / (hi - lo)).clamp(0.0, 1.0)
}

fn cartesian(
    w: u16,
    h: u16,
    points: &[(f64, f64)],
    connected: bool,
    put: &mut dyn FnMut(u16, u16, Cell),
) {
    let points = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite());
    let xs = limits(points.clone().map(|point| point.0));
    let ys = limits(points.clone().map(|point| point.1));
    let left = u16::from(w > 1);
    let plot_h = h - u16::from(h > 1);
    let mut raster = Raster::new(w, h);
    let (right, bottom) = (i32::from(w - left) * 2 - 1, i32::from(plot_h) * 4 - 1);
    let mut previous = None;
    for (x, y) in points {
        let point = (
            i32::from(left) * 2 + (unit(x, xs) * f64::from(right)).round() as i32,
            ((1.0 - unit(y, ys)) * f64::from(bottom)).round() as i32,
        );
        match previous {
            Some(start) if connected => raster.line(start, point, COLORS[0]),
            _ => raster.dot(point.0, point.1, COLORS[0]),
        }
        previous = Some(point);
    }
    raster.axes(0, i32::from(h) * 4 - 1);
    raster.paint(put);
}

fn function_plot(
    w: u16,
    h: u16,
    expression: &Expression,
    x: (f64, f64),
    y: Option<(f64, f64)>,
    curve: Rgb,
    put: &mut dyn FnMut(u16, u16, Cell, Option<DotLayer>),
) {
    if !x.0.is_finite() || !x.1.is_finite() || x.0 >= x.1 {
        return;
    }
    let sample = |t: f64| expression.at(x.0 * (1.0 - t) + x.1 * t);
    let coarse = i32::from(w) * 2 - 1;
    let y = y.unwrap_or_else(|| {
        limits(
            (0..=coarse)
                .map(|i| sample(f64::from(i) / f64::from(coarse)))
                .filter(|v| v.is_finite()),
        )
    });
    let finite_y = y.0.is_finite() && y.1.is_finite() && y.0 <= y.1;
    let y_labels = [axis_label(y.0), axis_label(y.1)];
    let gutter = (y_labels[0].len().max(y_labels[1].len()) + 1) as u16;
    let left = if finite_y && h >= 3 && w.saturating_sub(gutter) >= 8 {
        gutter
    } else {
        0
    };
    let x_labels = [axis_label(x.0), axis_label(x.1)];
    let has_bottom_labels = h >= 3 && usize::from(w - left) > x_labels[0].len() + x_labels[1].len();
    let (plot_w, plot_h) = (w - left, h - u16::from(has_bottom_labels));
    let (right, bottom) = (i32::from(plot_w) * 2 - 1, i32::from(plot_h) * 4 - 1);
    let to_row = |value| ((1.0 - unit(value, y)) * f64::from(bottom)).round() as i32;
    let in_range = |value: f64| value.is_finite() && value >= y.0 && value <= y.1;
    let mut raster = Raster::new(plot_w, plot_h);
    let mut previous = None;
    for i in 0..=right {
        let value = sample(f64::from(i) / f64::from(right));
        if !in_range(value) {
            previous = None;
            continue;
        }
        let point = (i, to_row(value));
        raster.dot(point.0, point.1, COLORS[0]);
        if let Some(start) = previous {
            let middle = sample((f64::from(i) - 0.5) / f64::from(right));
            if in_range(middle) {
                raster.line(start, point, COLORS[0]);
            }
        }
        previous = Some(point);
    }
    let axis_x = (unit(0.0, x) * f64::from(right)).round() as i32;
    let axis_y = if finite_y { to_row(0.0) } else { bottom };
    raster.paint_layers(axis_x, axis_y, curve, &mut |x, y, cell, layer| {
        put(x + left, y, cell, layer)
    });
    let put = &mut |x, y, cell| put(x, y, cell, None);
    let muted = NamedColor::Muted;
    if left != 0 {
        caption(&y_labels[1], 0, 0, left - 1, muted, put);
        caption(&y_labels[0], 0, plot_h - 1, left - 1, muted, put);
    }
    if has_bottom_labels {
        caption(&x_labels[0], left, plot_h, w, muted, put);
        caption(
            &x_labels[1],
            w - x_labels[1].len() as u16,
            plot_h,
            w,
            muted,
            put,
        );
    }
}

fn bars(w: u16, h: u16, values: &[f64], ticks: &[f64], put: &mut dyn FnMut(u16, u16, Cell)) {
    const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() {
        return;
    }
    let max = values
        .iter()
        .chain(ticks)
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0, f64::max);
    let labels: Vec<_> = ticks
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|tick| (tick, axis_label(tick)))
        .collect();
    let label_width = labels
        .iter()
        .map(|(_, label)| label.len())
        .max()
        .unwrap_or(0) as u16;
    let axis = if w > label_width.saturating_add(3) && h >= 3 {
        Some(label_width)
    } else {
        None
    };
    let left = axis.map_or(0, |col| col + 1);
    let height = if axis.is_some() {
        h - 2
    } else {
        h.saturating_sub(1)
    };
    let bottom = if axis.is_some() { h - 1 } else { height };
    let width = usize::from(w - left);
    let bins = values.len().min(width);
    for bin in 0..bins {
        let a = bin * values.len() / bins;
        let b = (bin + 1) * values.len() / bins;
        let value = values[a..b].iter().copied().fold(0.0, f64::max);
        let x = left + (bin * width / bins) as u16;
        let end = left + ((bin + 1) * width / bins) as u16;
        let stop = if end - x >= 3 { end - 1 } else { end };
        let mut eighths = if max == 0.0 {
            0
        } else {
            (value / max * f64::from(height) * 8.0).round() as usize
        };
        for row in (0..height).rev() {
            if eighths == 0 {
                break;
            }
            for col in x..stop {
                put(col, row, colored(BLOCKS[eighths.min(8)], COLORS[0]));
            }
            eighths = eighths.saturating_sub(8);
        }
        let label = axis_label(value);
        let size = label.len() as u16;
        if bottom < h && size <= end - x {
            caption(
                &label,
                x + (stop - x).saturating_sub(size) / 2,
                bottom,
                end,
                NamedColor::Text,
                put,
            );
        }
    }
    if let Some(col) = axis {
        let muted = NamedColor::Muted;
        for row in 0..height {
            put(col, row, colored('│', muted));
        }
        put(col, height, colored('└', muted));
        for x in left..w {
            put(x, height, colored('─', muted));
        }
        let mut last = None;
        for (tick, label) in labels {
            let row = if max == 0.0 {
                height
            } else {
                height - (tick / max * f64::from(height)).round() as u16
            };
            if last == Some(row) {
                continue;
            }
            last = Some(row);
            caption(&label, col - label.len() as u16, row, col, muted, put);
            put(
                col,
                row,
                colored(if row == height { '└' } else { '┤' }, muted),
            );
        }
    }
}

fn axis_label(value: f64) -> String {
    if value != 0.0 && (value.abs() >= 1e6 || value.abs() < 0.01) {
        format!("{value:.1e}")
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn ring(
    w: u16,
    h: u16,
    values: &[f64],
    colors: &[NamedColor],
    put: &mut dyn FnMut(u16, u16, Cell),
) {
    let sum: f64 = values
        .iter()
        .filter(|value| value.is_finite() && **value > 0.0)
        .sum();
    if sum <= 0.0 || !sum.is_finite() {
        return;
    }
    let mut angle = 0.0;
    let ends: Vec<_> = values
        .iter()
        .map(|&part| {
            if part.is_finite() && part > 0.0 {
                angle += part / sum;
            }
            angle
        })
        .collect();
    let mut raster = Raster::new(w, h);
    let (cx, cy) = (f64::from(w) - 0.5, f64::from(h) * 2.0 - 0.5);
    let radius = cx.min(cy);
    if radius < 1.0 {
        raster.dot(cx.round() as i32, cy.round() as i32, colors[0]);
        raster.paint(put);
        return;
    }
    for y in 0..i32::from(h) * 4 {
        for x in 0..i32::from(w) * 2 {
            let (dx, dy) = (f64::from(x) - cx, f64::from(y) - cy);
            if !(radius * 0.67..=radius).contains(&dx.hypot(dy)) {
                continue;
            }
            let angle = dx.atan2(-dy).rem_euclid(TAU) / TAU;
            let sector = ends
                .partition_point(|&end| end <= angle)
                .min(ends.len() - 1);
            raster.dot(x, y, colors[sector % colors.len()]);
        }
    }
    raster.paint(put);
}

fn caption(
    text: &str,
    x: u16,
    y: u16,
    w: u16,
    color: NamedColor,
    put: &mut dyn FnMut(u16, u16, Cell),
) {
    let mut col = usize::from(x);
    for ch in text.chars() {
        let width = str_width(ch.encode_utf8(&mut [0; 4]));
        if col + width > usize::from(w) {
            break;
        }
        if width == 0 {
            continue;
        }
        put(col as u16, y, colored(ch, color));
        col += width;
    }
}

fn timeline(w: u16, h: u16, tasks: &[(String, f64, f64)], put: &mut dyn FnMut(u16, u16, Cell)) {
    let range = limits(tasks.iter().flat_map(|(_, a, b)| [*a, *b]));
    let left = tasks
        .iter()
        .map(|(label, _, _)| str_width(label) + 1)
        .max()
        .unwrap_or(0)
        .min(usize::from(w / 2)) as u16;
    let length = w - left;
    for (row, (label, start, end)) in tasks.iter().take(usize::from(h)).enumerate() {
        let y = row as u16;
        caption(label, 0, y, left.saturating_sub(1), NamedColor::Text, put);
        let x = left + (unit(*start, range) * f64::from(length - 1)).floor() as u16;
        let right = left + (unit(*end, range) * f64::from(length)).ceil() as u16;
        for col in x..right.max(x + 1).min(w) {
            put(col, y, colored('━', COLORS[row % COLORS.len()]));
        }
    }
}

fn network(
    w: u16,
    h: u16,
    nodes: &[Node],
    edges: &[(usize, usize)],
    directed: bool,
    put: &mut dyn FnMut(u16, u16, Cell),
) {
    const JOINS: [char; 16] = [
        ' ', '│', '─', '└', '│', '│', '┌', '├', '─', '┘', '─', '┴', '┐', '┤', '┬', '┼',
    ];

    let positions: Vec<_> = nodes
        .iter()
        .map(|node| {
            (
                i32::from(node.x.min(100)) * i32::from(w - 1) / 100,
                i32::from(node.y.min(100)) * i32::from(h - 1) / 100,
            )
        })
        .collect();
    let index = |x: i32, y: i32| y as usize * usize::from(w) + x as usize;
    let mut joins = vec![0u8; usize::from(w) * usize::from(h)];
    let mut arrows = Vec::new();
    for &(a, b) in edges {
        let (Some(&(ax, ay)), Some(&(bx, by))) = (positions.get(a), positions.get(b)) else {
            continue;
        };
        let middle = (ay + by) / 2;
        let route = [(ax, ay), (ax, middle), (bx, middle), (bx, by)];
        for segment in route.windows(2) {
            let [(mut x, mut y), (end_x, end_y)] = [segment[0], segment[1]];
            let (dx, dy) = ((end_x - x).signum(), (end_y - y).signum());
            let (out, incoming) = match (dx, dy) {
                (1, 0) => (2, 8),
                (-1, 0) => (8, 2),
                (0, 1) => (4, 1),
                (0, -1) => (1, 4),
                _ => continue,
            };
            while (x, y) != (end_x, end_y) {
                joins[index(x, y)] |= out;
                (x, y) = (x + dx, y + dy);
                joins[index(x, y)] |= incoming;
            }
        }
        if directed {
            let (x, y, arrow) = if (by - middle).abs() > 1 || (ax == bx && (by - ay).abs() > 1) {
                let step = (by - ay).signum();
                (bx, by - step, if step > 0 { '↓' } else { '↑' })
            } else if (bx - ax).abs() > 1 {
                let step = (bx - ax).signum();
                (bx - step, middle, if step > 0 { '→' } else { '←' })
            } else {
                continue;
            };
            arrows.push((x as u16, y as u16, arrow));
        }
    }
    for (i, mask) in joins.iter().copied().enumerate() {
        if mask != 0 {
            put(
                (i % usize::from(w)) as u16,
                (i / usize::from(w)) as u16,
                colored(JOINS[usize::from(mask)], COLORS[0]),
            );
        }
    }
    for (x, y, arrow) in arrows {
        put(x, y, colored(arrow, COLORS[0]));
    }
    let mut occupied = joins;
    for (node, &(x, y)) in nodes.iter().zip(&positions) {
        let (x, y) = (x as u16, y as u16);
        let (mark, color) = if node.decision {
            ('◆', COLORS[2])
        } else {
            ('■', COLORS[1])
        };
        put(x, y, colored(mark, color));
    }
    for &(x, y) in &positions {
        occupied[index(x, y)] = 1;
    }
    for (node, &(x, y)) in nodes.iter().zip(&positions) {
        let Ok(width) = i32::try_from(str_width(&node.label)) else {
            continue;
        };
        let start = [x + 2, x - width - 1].into_iter().find(|&start| {
            start >= 0
                && width <= i32::from(w) - start
                && (start..start + width).all(|col| occupied[index(col, y)] == 0)
        });
        let Some(start) = start else { continue };
        caption(
            &node.label,
            start as u16,
            y as u16,
            w,
            NamedColor::Text,
            put,
        );
        for col in start..start + width {
            occupied[index(col, y)] = 1;
        }
    }
}
