use crate::{AppState, Element, ElementData, Align, InputExpansion, Position};

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub index: usize,
}

pub fn measure_tree(app: &AppState, trm_w: u16, trm_h: u16) -> Vec<Rect> {
    let mut rects = vec![Rect { x: 0, y: 0, w: 0, h: 0, index: 0 }; app.elements.len()];
    walk(app, &app.elements[0], 0, 0, trm_w, trm_h, &mut rects);
    rects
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
            ElementData::ListData { items, .. } => (items.len() as u16).min(avail_h),
            _ => avail_h,
        },
    };
    (w, h)
}

fn walk(app: &AppState, el: &Element, px: u16, py: u16, avail_w: u16, avail_h: u16, rects: &mut Vec<Rect>) {
    if !el.style.visible { return; } // скрытый не рисуется и места в потоке не занимает

    let margin = el.style.margin;

    // центр: сначала мерим по всей зоне (сдвига ещё нет), потом ставим
    // так, чтобы вокруг остались равные поля. при ресайзе зона меняется ->
    // элемент сам перецентрируется на следующем кадре
    let (x, y, w, h) = if el.style.align == Align::Center {
        let (w, h) = size_of(el, avail_w, avail_h);
        // сдвиг из стиля применяется поверх центра (absolute также берёт margin)
        let (shift_x, shift_y) = if el.style.position == Position::Absolute {
            (el.style_x().saturating_add(margin), el.style_y().saturating_add(margin))
        } else {
            (el.style_x(), 0)
        };
        let cx = px.saturating_add(avail_w.saturating_sub(w) / 2).saturating_add(shift_x);
        // у relative вертикалью владеет поток — центрируем только по горизонтали
        let cy = if el.style.position == Position::Absolute {
            py.saturating_add(avail_h.saturating_sub(h) / 2)
        } else {
            py
        };
        (cx, cy.saturating_add(shift_y), w, h)
    } else {
        let (x, y) = if el.style.position == Position::Relative {
            (px.saturating_add(el.style_x()), py)
        } else {
            (el.style_x().saturating_add(margin), el.style_y().saturating_add(margin))
        };

        let shifted_right = x.saturating_sub(px); // сколько колонок занято слева от элемента
        let shifted_down = y.saturating_sub(py);  // сколько строк занято над элементом
        let free_w = avail_w.saturating_sub(shifted_right);
        let free_h = avail_h.saturating_sub(shifted_down);

        let (w, h) = size_of(el, free_w, free_h);
        (x, y, w, h)
    };

    let idx = el.index;
    if idx >= rects.len() { return; } // защита от кривого дерева
    rects[idx] = Rect { x, y, w, h, index: idx };

    // контентная зона = box - padding * 2
    let inset = content_inset(el);
    let inner_x = x.saturating_add(inset);
    let inner_y = y.saturating_add(inset);
    let inner_w = w.saturating_sub(inset * 2);
    let inner_h = h.saturating_sub(inset * 2);

    // вертикальный поток
    // child = cursor_y + margin
    let mut cursor_y = inner_y;
    for &child_index in &el.children {
        let child = &app.elements[child_index];
        if !child.style.visible { continue; } // скрытый — не в потоке

        if child.style.position == Position::Absolute {
            // absolute не двигает курсор
            walk(app, child, inner_x, inner_y, inner_w, inner_h, rects);
            continue;
        }

        let child_y = cursor_y.saturating_add(child.style.margin);
        let free_h_for_child = inner_h.saturating_sub(child_y.saturating_sub(inner_y));
        walk(app, child, inner_x, child_y, inner_w, free_h_for_child, rects);
        cursor_y = child_y.saturating_add(rects[child_index].h);
    }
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
    rects.get(index).map_or(1, |r| (r.w.saturating_sub(inset * 2) as usize).max(1))
}

fn input_size(el: &Element, avail_w: u16, avail_h: u16) -> (u16, u16) {
    let ElementData::InputData { placeholder, value, max_width, max_height, direction_expansion, .. } = &el.data else {
        return measure(el, avail_w, avail_h);
    };

    let inset = content_inset(el);
    let text = if value.is_empty() { placeholder } else { value };
    let text_len = text.chars().count() as u16;

    let base_w = match el.style.width {
        Some(w) => w.min(avail_w),
        None => avail_w,
    };
    let base_h = match el.style.height {
        Some(h) => h.min(avail_h),
        None => 0,
    };

    let inner_w = base_w.saturating_sub(inset * 2).max(1);

    match direction_expansion {
        InputExpansion::Down => {
            let lines = text_len.div_ceil(inner_w).max(1);
            let h = lines.saturating_add(inset * 2);
            let h = h.min(*max_height as u16).max(base_h);
            (base_w, h)
        }
        InputExpansion::Right => {
            let w = text_len.saturating_add(inset * 2);
            let w = w.min(*max_width as u16).max(base_w).min(avail_w);
            (w, base_h)
        }
        InputExpansion::RightDown => {
            let w = text_len.saturating_add(inset * 2);
            let w = w.min(*max_width as u16).max(base_w).min(avail_w);
            let inner_w_new = w.saturating_sub(inset * 2).max(1);
            let lines = text_len.div_ceil(inner_w_new).max(1);
            let h = lines.saturating_add(inset * 2);
            let h = h.min(*max_height as u16).max(base_h);
            (w, h)
        }
        InputExpansion::None => (base_w, base_h),
    }
}


