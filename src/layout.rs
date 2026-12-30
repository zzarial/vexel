use crate::{AppState, Element, ElementData, Align, InputExpansion, Position};

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub index: usize,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Geometry {
    pub(crate) x: u16,
    pub(crate) y: i64,
    pub(crate) w: u16,
    pub(crate) h: u16,
}

impl Geometry {
    fn inset(self, inset: u16) -> Self {
        let padding = inset.saturating_mul(2);
        Self {
            x: self.x.saturating_add(inset),
            y: self.y + i64::from(inset),
            w: self.w.saturating_sub(padding),
            h: self.h.saturating_sub(padding),
        }
    }

    fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (u32::from(self.x) + u32::from(self.w))
            .min(u32::from(other.x) + u32::from(other.w));
        let bottom = (self.y + i64::from(self.h)).min(other.y + i64::from(other.h));
        Self {
            x,
            y,
            w: right.saturating_sub(u32::from(x)) as u16,
            h: (bottom - y).max(0) as u16,
        }
    }

    pub(crate) fn contains(self, x: u16, y: u16) -> bool {
        x >= self.x && x - self.x < self.w
            && i64::from(y) >= self.y && i64::from(y) - self.y < i64::from(self.h)
    }

    pub(crate) fn rect(self, index: usize) -> Rect {
        Rect { x: self.x, y: self.y.clamp(0, i64::from(u16::MAX)) as u16, w: self.w, h: self.h, index }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Placement {
    pub(crate) area: Geometry,
    pub(crate) visible: Geometry,
    pub(crate) max_scroll: i64,
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) placements: Vec<Placement>,
    pub(crate) paint_order: Vec<usize>,
}

pub fn measure_tree(app: &AppState, trm_w: u16, trm_h: u16) -> Vec<Rect> {
    let mut placements = vec![Placement::default(); app.elements.len()];
    walk(app, &app.elements[0], 0, 0, trm_w, Some(trm_h), &mut placements);
    placements.into_iter().enumerate()
        .map(|(index, placement)| placement.area.rect(index))
        .collect()
}

pub(crate) fn layout_frame(app: &AppState, w: u16, h: u16) -> Layout {
    let screen = Geometry { x: 0, y: 0, w, h };
    let mut layout = Layout {
        placements: vec![Placement::default(); app.elements.len()],
        paint_order: Vec::new(),
    };
    walk(app, &app.elements[0], 0, 0, w, Some(h), &mut layout.placements);
    project(app, 0, 0, screen, &mut layout);
    layout
}

fn project(app: &AppState, index: usize, offset: i64, clip: Geometry, layout: &mut Layout) {
    let el = &app.elements[index];
    if !el.style.visible { return; }

    let offset = if el.style.position == Position::Absolute { 0 } else { offset };
    let placement = &mut layout.placements[index];
    placement.area.y -= offset;
    placement.visible = placement.area.intersect(clip);
    if placement.visible.w > 0 && placement.visible.h > 0 {
        layout.paint_order.push(index);
    }

    let (offset, clip) = if let Some(scroll) = app.scroll_offsets.get(&index) {
        let viewport = placement.area.inset(content_inset(el));
        (offset + scroll.get().clamp(0, placement.max_scroll), clip.intersect(viewport))
    } else if matches!(el.data, ElementData::GridData { .. }) {
        (offset, clip.intersect(placement.area.inset(content_inset(el))))
    } else {
        (offset, clip)
    };
    for &child in &el.children {
        project(app, child, offset, clip, layout);
    }
}

// Some -> зажать по доступной зоне, None -> максимум - margin
fn size_of(el: &Element, avail_w: u16, avail_h: u16) -> (u16, u16) {
    let is_input = matches!(el.data, ElementData::InputData { .. });
    if is_input {
        input_size(el, avail_w, avail_h)
    } else {
        measure(el, avail_w, avail_h)
    }
}

pub fn measure(el: &Element, avail_w: u16, avail_h: u16) -> (u16, u16) {
    let w = match el.style.width {
        Some(w) => w.min(avail_w),
        None => avail_w,
    };
    let h = match el.style.height {
        Some(h) => h.min(avail_h),
        None => match &el.data {
            // список без высоты = по числу элементов
            ElementData::ListData { items, .. } => items.len().min(usize::from(avail_h)) as u16,
            ElementData::PairData { .. } | ElementData::CanvasData(_) | ElementData::LayeredCanvasData(_) => 1u16
                .saturating_add(content_inset(el).saturating_mul(2))
                .min(avail_h),
            ElementData::RichTextData(text) => text_height(el, &text.text, w).min(avail_h),
            _ => avail_h,
        },
    };
    (w, h)
}

fn walk(
    app: &AppState,
    el: &Element,
    px: u16,
    py: i64,
    avail_w: u16,
    avail_h: Option<u16>,
    placements: &mut [Placement],
) {
    if !el.style.visible { return; }

    let height = avail_h.unwrap_or(u16::MAX);
    let margin = el.style.margin;
    let positioned = el.style.position != Position::Relative;
    let (x, y, w, h) = if el.style.align == Align::Center {
        let (w, h) = flow_size(app, el, avail_w, avail_h);
        let (shift_x, shift_y) = if positioned {
            (el.style_x().saturating_add(margin), el.style_y().saturating_add(margin))
        } else {
            (el.style_x(), 0)
        };
        let x = px.saturating_add(avail_w.saturating_sub(w) / 2).saturating_add(shift_x);
        let y = if positioned { py + i64::from(height.saturating_sub(h) / 2) } else { py };
        (x, y + i64::from(shift_y), w, h)
    } else {
        let (x, y) = match el.style.position {
            Position::Relative => (px.saturating_add(el.style_x()), py),
            Position::Local => (
                px.saturating_add(el.style_x()).saturating_add(margin),
                py + i64::from(el.style_y().saturating_add(margin)),
            ),
            Position::Absolute => (
                el.style_x().saturating_add(margin),
                i64::from(el.style_y().saturating_add(margin)),
            ),
        };
        let free_w = avail_w.saturating_sub(x.saturating_sub(px));
        let free_h = avail_h.map(|h| (i64::from(h) - (y - py).max(0)).max(0) as u16);
        let (w, h) = flow_size(app, el, free_w, free_h);
        (x, y, w, h)
    };

    let area = Geometry { x, y, w, h };
    placements[el.index].area = area;
    let inner = area.inset(content_inset(el));
    let scrollable = app.scroll_offsets.contains_key(&el.index);
    if let Some(grid) = grid_flow(app, el, inner.w) {
        for cell in &grid.cells {
            walk(app, cell.child, inner.x.saturating_add(cell.x), inner.y + i64::from(cell.y),
                 grid.column_width, None, placements);
        }
        for &index in &el.children {
            let child = &app.elements[index];
            if child.style.position != Position::Relative {
                walk(app, child, inner.x, inner.y, inner.w, Some(inner.h), placements);
            }
        }
        if scrollable && inner.w > 0 {
            placements[el.index].max_scroll = i64::from(grid.height.saturating_sub(inner.h));
        }
        return;
    }
    let natural_flow = scrollable || (avail_h.is_none() && el.style.height.is_none()
        && matches!(el.data, ElementData::BoxData { .. }));
    let mut cursor_y = inner.y;

    for &child_index in &el.children {
        let child = &app.elements[child_index];
        if !child.style.visible { continue; }

        if child.style.position != Position::Relative {
            walk(app, child, inner.x, inner.y, inner.w, Some(inner.h), placements);
            continue;
        }

        let child_y = cursor_y + i64::from(child.style.margin);
        let remaining = (inner.y + i64::from(inner.h) - child_y).max(0) as u16;
        let child_height = if natural_flow { None } else { Some(remaining) };
        walk(app, child, inner.x, child_y, inner.w, child_height, placements);
        cursor_y = child_y + i64::from(placements[child_index].area.h);
    }

    if scrollable && inner.w > 0 && inner.h > 0 {
        placements[el.index].max_scroll = (cursor_y - inner.y - i64::from(inner.h)).max(0);
    }
}

fn flow_size(app: &AppState, el: &Element, width: u16, height: Option<u16>) -> (u16, u16) {
    if let Some(height) = height {
        return size_of(el, width, height);
    }
    let (w, h) = size_of(el, width, u16::MAX);
    if el.style.height.is_some() {
        return (w, h);
    }

    let inset = content_inset(el).saturating_mul(2);
    let inner_w = w.saturating_sub(inset);
    let content_height = match &el.data {
        ElementData::TextData(text) | ElementData::LabelData(text) => {
            return (w, text_height(el, text, w));
        }
        ElementData::BoxData { .. } => {
            el.children.iter().map(|&index| &app.elements[index])
                .filter(|child| child.style.visible && child.style.position == Position::Relative)
                .fold(0u16, |total, child| {
                    let width = if child.style.align == Align::Center {
                        inner_w
                    } else {
                        inner_w.saturating_sub(child.style_x())
                    };
                    let (_, height) = flow_size(app, child, width, None);
                    total.saturating_add(child.style.margin).saturating_add(height)
                })
        }
        ElementData::GridData { .. } => grid_flow(app, el, inner_w).map_or(0, |grid| grid.height),
        ElementData::InputData { .. } => return (w, h.max(1u16.saturating_add(inset))),
        ElementData::ButtonData { .. } => 1,
        ElementData::CanvasData(_) | ElementData::LayeredCanvasData(_) | ElementData::ListData { .. } | ElementData::PairData { .. } | ElementData::RichTextData(_) => return (w, h),
    };
    (w, content_height.saturating_add(inset))
}

fn text_height(el: &Element, text: &str, width: u16) -> u16 {
    let inset = content_inset(el).saturating_mul(2);
    let width = width.saturating_sub(inset);
    let rows = crate::text::rows(text, usize::from(width)).count();
    (rows.min(usize::from(u16::MAX)) as u16).saturating_add(inset)
}

struct GridCell<'a> {
    child: &'a Element,
    x: u16,
    y: u16,
}

struct GridFlow<'a> {
    column_width: u16,
    height: u16,
    cells: Vec<GridCell<'a>>,
}

fn grid_flow<'a>(app: &'a AppState, el: &Element, width: u16) -> Option<GridFlow<'a>> {
    let ElementData::GridData { max_columns, min_column_width } = el.data else { return None };
    // Одна пустая колонка и строка между ячейками.
    let columns = ((u32::from(width) + 1) / (u32::from(min_column_width.max(1)) + 1))
        .clamp(1, u32::from(max_columns.max(1))) as u16;
    let column_width = width.saturating_sub(columns - 1) / columns;
    let mut grid = GridFlow { column_width, height: 0, cells: Vec::new() };
    let mut row_height = 0;

    for &index in &el.children {
        let child = &app.elements[index];
        if !child.style.visible || child.style.position != Position::Relative {
            continue;
        }
        let col = (grid.cells.len() % usize::from(columns)) as u16;
        if col == 0 && !grid.cells.is_empty() {
            grid.height = grid.height.saturating_add(row_height).saturating_add(1);
            row_height = 0;
        }
        let available_width = if child.style.align == Align::Center {
            column_width
        } else {
            column_width.saturating_sub(child.style_x())
        };
        let (_, height) = flow_size(app, child, available_width, None);
        row_height = row_height.max(child.style.margin.saturating_add(height));
        grid.cells.push(GridCell {
            child,
            x: col.saturating_mul(column_width.saturating_add(1)),
            y: grid.height.saturating_add(child.style.margin),
        });
    }
    grid.height = grid.height.saturating_add(row_height);
    Some(grid)
}

pub fn content_inset(el: &Element) -> u16 {
    let border: u16 = if el.style.border.is_some() { 1 } else { 0 };
    border.saturating_add(el.style.padding)
}

// inner width элемента в символах: rect минус inset с обеих сторон.
// тот же размер, которым draw_input переносит строки и рисует каретку
pub(crate) fn inner_width(app: &AppState, index: usize) -> usize {
    let (w, h) = crossterm::terminal::size().unwrap_or((80, 24));
    let rects = measure_tree(app, w, h);
    let inset = content_inset(&app.elements[index]);
    rects.get(index).map_or(1, |r| (r.w.saturating_sub(inset.saturating_mul(2)) as usize).max(1))
}

fn input_size(el: &Element, avail_w: u16, avail_h: u16) -> (u16, u16) {
    let ElementData::InputData { placeholder, value, max_width, max_height, direction_expansion, .. } = &el.data else {
        return measure(el, avail_w, avail_h);
    };

    let inset = content_inset(el);
    let text = if value.is_empty() { placeholder } else { value };
    let text_cols = crate::text::str_width(text) as u16;

    let base_w = match el.style.width {
        Some(w) => w.min(avail_w),
        None => avail_w,
    };
    let base_h = match el.style.height {
        Some(h) => h.min(avail_h),
        None => 0,
    };

    let inner_w = base_w.saturating_sub(inset.saturating_mul(2)).max(1);

    match direction_expansion {
        InputExpansion::Down => {
            let lines = crate::text::hard_rows(text, usize::from(inner_w)).count() as u16;
            let h = lines.saturating_add(inset.saturating_mul(2));
            let h = h.min(*max_height as u16).max(base_h);
            (base_w, h)
        }
        InputExpansion::Right => {
            let w = text_cols.saturating_add(inset.saturating_mul(2));
            let w = w.min(*max_width as u16).max(base_w).min(avail_w);
            (w, base_h)
        }
        InputExpansion::RightDown => {
            let w = text_cols.saturating_add(inset.saturating_mul(2));
            let w = w.min(*max_width as u16).max(base_w).min(avail_w);
            let inner_w_new = w.saturating_sub(inset.saturating_mul(2)).max(1);
            let lines = crate::text::hard_rows(text, usize::from(inner_w_new)).count() as u16;
            let h = lines.saturating_add(inset.saturating_mul(2));
            let h = h.min(*max_height as u16).max(base_h);
            (w, h)
        }
        InputExpansion::None => (base_w, base_h),
    }
}


