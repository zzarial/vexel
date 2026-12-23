use crate::app::AppState;
use crate::element::{CaretMode, Element, ElementCode, ElementData, FocusMode, InputExpansion};
use crate::events::Event;
use crate::layout::{content_inset, measure_tree};
use crate::style::Style;

impl Element {
    pub fn input(id: &str, placeholder: &str, expansion: InputExpansion, style: Style) -> Self {
        let mut el = Self::new(id, ElementData::InputData {
            placeholder: placeholder.to_string(),
            value: String::new(),
            caret: 0,
            caret_mode: CaretMode::Hidden,
            max_width: 10,
            max_height: 4,
            direction_expansion: expansion,
        }, style);
        el.focus_mode = FocusMode::Click; // фокус по клику
        let el_id = id.to_string();
        el.code = Some(ElementCode {
            on_key: Some(Box::new(move |event: Event, app: &mut AppState| {
                let Some(index) = app.elements.iter().position(|e| e.id == el_id) else { return false };
                let (eaten, changed) = match event {
                    Event::Key(c)     => { app.elements[index].data.input_insert(c); (true, true) }
                    Event::Backspace  => { app.elements[index].data.input_backspace(); (true, true) }
                    Event::Delete     => { app.elements[index].data.input_delete(); (true, true) }
                    Event::Paste(t)   => { app.elements[index].data.input_paste(&t); (true, true) }
                    Event::Left       => { app.elements[index].data.input_caret_left(); (true, false) }
                    Event::Right      => { app.elements[index].data.input_caret_right(); (true, false) }
                    Event::Home       => { app.elements[index].data.input_caret_home(); (true, false ) }
                    Event::End        => { app.elements[index].data.input_caret_end(); (true, false ) }
                    Event::Up         => { let l = inner_width(app, index); (app.elements[index].data.input_caret_up(l), false) }
                    Event::Down       => { let l = inner_width(app, index); (app.elements[index].data.input_caret_down(l), false) }
                    _ => (false, false),
                };
                if !eaten { return false; }
                if changed {
                    let value = match &app.elements[index].data {
                        ElementData::InputData { value, .. } => value.clone(),
                        _ => String::new(),
                    };
                    let Some(cb) = app.elements.get_mut(index)
                        .and_then(|e| e.code.as_mut())
                        .and_then(|c| c.on_change.take()) else { return true };
                    let _ = cb(app, value);
                    if let Some(c) = app.elements.get_mut(index).and_then(|e| e.code.as_mut()) {
                        c.on_change = Some(cb);
                    }
                }
                true
            })),
            ..Default::default()
        });
        el
    }
}

impl ElementData {
    pub fn input_insert(&mut self, ch: char) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        let mut chars: Vec<char> = value.chars().collect();
        chars.insert(c, ch);
        *value = chars.into_iter().collect();
        *caret = c + 1;
    }
    pub fn input_backspace(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        if c == 0 { return; }
        let mut chars: Vec<char> = value.chars().collect();
        chars.remove(c - 1);
        *value = chars.into_iter().collect();
        *caret = c - 1;
    }
    pub fn input_delete(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        let mut chars: Vec<char> = value.chars().collect();
        if c < chars.len() { chars.remove(c); }
        *value = chars.into_iter().collect();
    }
    pub fn input_caret_left(&mut self) {
        let ElementData::InputData { caret, .. } = self else { return };
        *caret = caret.saturating_sub(1);
    }
    pub fn input_caret_right(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        *caret = (*caret + 1).min(value.chars().count());
    }

    pub fn input_caret_up(&mut self, line_len: usize) -> bool {
        let ElementData::InputData { caret, .. } = self else { return false };
        if line_len == 0 { return false }
        if  *caret < line_len { return true }
        *caret -= line_len;
        true
    }

    pub fn input_caret_down(&mut self, line_len: usize) -> bool {
        let ElementData::InputData { value, caret, .. } = self else { return false };
        if line_len == 0 { return false }
        let len = value.chars().count();
        if *caret + line_len >= len {
            *caret = len;
            return true;
        }
        *caret += line_len;
        true
    }

    pub fn input_caret_home(&mut self) {
        let ElementData::InputData { caret, .. } = self else { return };
        *caret = 0;
    }
    pub fn input_caret_end(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        *caret = value.chars().count();
    }
    // вставить текст в позицию каретки
    pub fn input_paste(&mut self, text: &str) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        let mut chars: Vec<char> = value.chars().collect();
        let n = text.chars().count();
        for (i, ch) in text.chars().enumerate() {
            chars.insert(c + i, ch);
        }
        *value = chars.into_iter().collect();
        *caret = c + n;
    }
}

// inner width элемента в символах: ширина rect минус рамка+паддинг с обеих сторон.
// rect берём из measure_tree по текущему размеру терминала — ровно то, чем рисует draw_input
fn inner_width(app: &AppState, index: usize) -> usize {
    let (w, h) = crossterm::terminal::size().unwrap_or((80, 24));
    let rects = measure_tree(app, w, h);
    let inset = content_inset(&app.elements[index]);
    rects.get(index).map_or(1, |r| (r.w.saturating_sub(inset * 2) as usize).max(1))
}


