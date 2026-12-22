use crate::app::AppState;
use crate::element::{Element, ElementCode, ElementData, FocusMode};
use crate::events::Event;
use crate::style::Style;

impl Element {
    pub fn list(id: &str, items: &[&str], style: Style) -> Self {
        let mut el = Self::new(id, ElementData::ListData {
            items: items.iter().map(|s| s.to_string()).collect(),
            selected: 0,
        }, style);
        el.focus_mode = FocusMode::None;
        let el_id = id.to_string();
        el.code = Some(ElementCode {
            on_key: Some(Box::new(move |event: Event, app: &mut AppState| {
                let Some(index) = app.elements.iter().position(|e| e.id == el_id) else { return false };
                match event {
                    Event::Up   => { app.elements[index].data.list_up(); true }
                    Event::Down => { app.elements[index].data.list_down(); true }
                    Event::Enter => {
                        let sel = match &app.elements[index].data {
                            ElementData::ListData { selected, .. } => *selected,
                            _ => 0,
                        };
                        let Some(cb) = app.elements.get_mut(index)
                            .and_then(|e| e.code.as_mut())
                            .and_then(|c| c.on_select.take()) else { return false };
                        let eaten = cb(app, sel);
                        if let Some(c) = app.elements.get_mut(index).and_then(|e| e.code.as_mut()) {
                            c.on_select = Some(cb);
                        }
                        eaten
                    }
                    _ => false, 
                }
            })),
            ..Default::default()
        });
        el
    }
}

impl ElementData {
    pub fn list_up(&mut self) {
        let ElementData::ListData { selected, .. } = self else { return };
        *selected = selected.saturating_sub(1);
    }

    // вниз: зажимаем последним элементом
    pub fn list_down(&mut self) {
        let ElementData::ListData { items, selected } = self else { return };
        *selected = (*selected + 1).min(items.len().saturating_sub(1));
    }

    // заменить набор элементов (фильтрация поиска): selected сбрасывается в 0
    pub fn list_replace(&mut self, items: &[&str]) {
        let ElementData::ListData { items: slot, selected } = self else { return };
        *slot = items.iter().map(|s| s.to_string()).collect();
        *selected = 0;
    }

    // строка по индексу. on_select берёт имя отсюда: после фильтрации
    // индексы в списке уже не совпадают с исходным набором
    pub fn list_item(&self, index: usize) -> Option<&str> {
        let ElementData::ListData { items, .. } = self else { return None };
        items.get(index).map(|s| s.as_str())
    }

    // эффективный конец текста: индекс сразу после последнего непробельного
    // символа. Хвостовые пробелы и пустые строки в выделение не попадают:
    // и подсветка, и позиция мыши зажимаются этим числом
    pub fn selectable_len(&self) -> usize {
        let text = match self {
            ElementData::TextData(t) | ElementData::LabelData(t) => t,
            ElementData::InputData { value, placeholder, .. } => {
                if value.is_empty() { placeholder } else { value }
            }
            _ => return 0,
        };
        text.trim_end().chars().count()
    }

}


#[cfg(test)]
mod tests;
