

use std::{cell::Cell, collections::HashMap};

use crate::element::{Element, ElementData, FocusMode};
use crate::style::{Style, Theme};

mod runtime;

pub struct AppState {
    pub elements: Vec<Element>,
    pub cursor: usize,
    pub prev: usize,
    pub focused: usize,
    pub general_focused: usize,
    pub focus_stack: Vec<(usize, usize)>, // стек пар (general, focused)
    pub theme: Theme,
    pub overlay: Option<usize>, // modal
    pub overlay_mode: OverlayMode,
    pub dirty: bool,
    pub anchor: Option<(usize, u16)>,
    pub head: Option<(usize, u16)>,
    pub hover: Option<usize>,
    pub(crate) pointer_target: Option<usize>,
    pub(crate) scroll_offsets: HashMap<usize, Cell<i64>>,
    pub class_styles: HashMap<String, Style>,
}

// что модалка пропускает наружу; всё false = блокирует всё вне себя
#[derive(Clone, Copy, Default)]
pub struct OverlayMode {
    pub keys: bool,
    pub mouse: bool,
    pub scroll: bool,
}

impl AppState {
    pub fn new() -> Self {
        let root = Element {
            id: "root".to_string(),
            index: 0,
            data: ElementData::BoxData { is_rounded: false },
            style: Style::default(),
            children: Vec::new(),
            parent: 0,
            code: None,
            focus_mode: FocusMode::None,
            class: String::new(),
        };
        let root_index = root.index;
        Self {
            elements: vec![root],
            cursor: root_index,
            focused: root_index,
            general_focused: root_index,
            focus_stack: Vec::new(),
            prev: root_index,
            theme: Theme::default(),
            overlay: None,
            overlay_mode: OverlayMode::default(),
            dirty: true,
            anchor: None,
            head: None,
            hover: None,
            pointer_target: None,
            scroll_offsets: HashMap::new(),
            class_styles: HashMap::new(),
        }
    }


    pub fn push_child(&mut self, mut element: Element) {
        let idx = self.elements.len();
        element.index = idx;
        element.parent = self.cursor;
        self.apply_class_style(&mut element);
        self.elements.push(element);
        self.elements[self.cursor].children.push(idx);
        self.prev = self.cursor;
        self.cursor = idx;
    }
    pub fn push_sibling(&mut self, mut element: Element) {
        let idx = self.elements.len();
        element.index = idx;
        let copy = self.cursor;
        self.cursor_up();
        element.parent = self.cursor;
        self.apply_class_style(&mut element);
        self.elements.push(element);
        self.elements[self.cursor].children.push(idx);
        self.prev = copy;
        self.cursor = idx;
    }
    pub fn delete_element(&mut self, index: usize) {
        let Some(el) = self.elements.get_mut(index) else { return };
        el.style.visible = false;
        if self.focused == index {
            self.focused = el.parent;
        }
    }

    // Find the first element with this ID.
    pub fn find_id(&self, id: &str) -> Option<usize> {
        self.elements.iter().position(|element| element.id == id)
    }

    pub fn set_class_style(&mut self, class: &str, style: Style) {
        if class.is_empty() { return; }
        for element in self.elements.iter_mut().filter(|element| element.class == class) {
            element.style = style.clone();
        }
        self.class_styles.insert(class.to_owned(), style);
        self.dirty = true;
    }

    fn apply_class_style(&self, element: &mut Element) {
        if let Some(style) = self.class_styles.get(&element.class) {
            element.style = style.clone();
        }
    }

    // Redraw only when the text changes.
    pub fn set_text(&mut self, id: &str, text: &str) {
        let Some(index) = self.find_id(id) else { return };
        let (ElementData::TextData(value) | ElementData::LabelData(value)) =
            &mut self.elements[index].data
        else { return };
        if value != text {
            text.clone_into(value);
            self.dirty = true;
        }
    }

    pub fn set_subtree_visible(&mut self, index: usize, visible: bool) {
        let Some(element) = self.elements.get(index) else { return };
        // Hide children first so focus can move out of the branch.
        for child in element.children.clone() {
            self.set_subtree_visible(child, visible);
        }
        if visible {
            self.elements[index].style.visible = true;
        } else {
            self.delete_element(index);
        }
        self.dirty = true;
    }

    /// Enables vertical wheel scrolling for a container's relative children.
    /// The container's size determines how much of its content is visible.
    pub fn set_scrollable(&mut self, index: usize, enabled: bool) {
        if index >= self.elements.len() { return; }
        if enabled {
            self.scroll_offsets.entry(index).or_default();
        } else {
            self.scroll_offsets.remove(&index);
        }
        self.dirty = true;
    }
    pub fn update_element(&mut self, mut element: Element) {
        let idx = element.index;
        let Some(current) = self.elements.get(idx) else { return };
        if current.class != element.class {
            self.apply_class_style(&mut element);
            self.dirty = true;
        }
        let slot = &mut self.elements[idx];
        element.parent = slot.parent;
        if element.children.is_empty() {
            element.children = std::mem::take(&mut slot.children);
        }
        if element.code.is_none() {
            element.code = slot.code.take();
        }
        *slot = element;
    }
    pub fn cursor_up(&mut self) {
        if self.cursor == 0 { return }
        self.prev = self.cursor;
        self.cursor = self.elements[self.cursor].parent;
    }
    pub fn cursor_down(&mut self) {
        if self.elements[self.cursor].children.is_empty() { return }
        self.prev = self.cursor;
        self.cursor = self.elements[self.cursor].children[0];
    }
    pub fn back_cursor(&mut self) {
        std::mem::swap(&mut self.cursor, &mut self.prev);
    }

    pub fn open_general(&mut self, idx: usize) {
        self.focus_stack.push((self.general_focused, self.focused));
        self.general_focused = idx;
        self.focused = self.first_focusable_child(idx);
    }

    pub fn close_general(&mut self) {
        let (general, focused) = self.focus_stack.pop().unwrap_or((0, self.focused));
        self.general_focused = general;
        self.focused = focused;
    }

    pub fn set_general(&mut self, idx: usize) {
        if idx == self.general_focused { return; }
        self.general_focused = idx;
        self.focused = self.first_focusable_child(idx);
    }

    fn first_focusable_child(&self, idx: usize) -> usize {
        let Some(el) = self.elements.get(idx) else { return self.focused };
        for &child in &el.children {
            if self.elements.get(child).is_some_and(|c| c.focus_mode != FocusMode::None) {
                return child;
            }
        }
        self.focused
    }

    // целевой элемент лежит внутри поддерева ancestor?
    pub(crate) fn is_inside(&self, mut current: usize, ancestor: usize) -> bool {
        loop {
            if current == ancestor { return true; }
            let parent = self.elements[current].parent;
            if parent == current { return false; } // дошли до root — клик был мимо
            current = parent;
        }
    }

}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

// паника при ошибке в колбеке
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::cursor::Show);
        default_hook(info);
    }));
}


