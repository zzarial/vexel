use crate::app::AppState;
use crate::events::Event;
use crate::style::Style;

pub struct Element {
    pub id: String,
    pub index: usize,
    pub data: ElementData,
    pub style: Style,
    pub children: Vec<usize>,
    pub parent: usize,
    pub code: Option<ElementCode>,
    pub focus_mode: u8,// o - none, 1 - click, 2 - move, 3 - хвост цепочки
}

impl Element {
    pub(crate) fn new(id: &str, data: ElementData, style: Style) -> Self {//custom
        Self {
            id: id.to_string(),
            index: 0,
            data,
            style,
            children: Vec::new(),
            parent: 0,
            code: None,
            focus_mode: 0,
        }
    }
  
    pub fn text(id: &str, text: &str, style: Style) -> Self {
        Self::new(id, ElementData::TextData(text.to_string()), style)
    }
    pub fn label(id: &str, text: &str, style: Style) -> Self {
        Self::new(id, ElementData::LabelData(text.to_string()), style)
    }
    pub fn container(id: &str, style: Style) -> Self {
        Self::new(id, ElementData::BoxData { is_rounded: false }, style)
    }
    // большой контейнер со скруглёнными углами ╭╮╰╯
    pub fn container_rounded(id: &str, style: Style) -> Self {
        let mut el = Self::new(id, ElementData::BoxData { is_rounded: true }, style);
        el.focus_mode = 2; // move: hover двигает фокус; подсветка рамки — через on_focus/on_unfocus
        el
    }
    pub fn button(id: &str, label: &str, style: Style) -> Self {
        let mut el = Self::new(id, ElementData::ButtonData { label: label.to_string() }, style);
        el.focus_mode = 1; // фокус по клику
        el
    }
}

pub fn clone_element(el: &Element) -> Element {
    Element {
        id: el.id.clone(),
        index: el.index,
        data: el.data.clone(),
        style: el.style.clone(),
        children: el.children.clone(),
        parent: el.parent,
        code: None,
        focus_mode: el.focus_mode,
    }
  }

#[derive(Clone)]
pub enum ElementData {
    BoxData { is_rounded: bool },
    TextData(String),
    LabelData(String),
    ButtonData { label: String },
    InputData {
        placeholder: String,
        value: String,
        caret: usize,       // позиция курсора в символах value
        caret_mode: usize,  // 0 выключена | 1 включена, при фокусе не показываем каретку |
                            // 2 зависит от фокуса окна  динамическая
        max_width: usize,
        max_height: usize,
        direction_expansion: i8, // 0 no expansion, 1 down, 2 rigth, 3 rigth + down
    },
    // список строк. selected = индекс активного элемента: полоса-подсветка
    // на всю ширину строки. навигация list_up/list_down, отрисовка draw_list
    ListData {
        items: Vec<String>,
        selected: usize,
    },
}

#[derive(Default)]
pub struct ElementCode {
    pub on_click: Option<Box<dyn Fn(Event, &mut AppState) -> bool>>,
    pub on_key: Option<Box<dyn Fn(Event, &mut AppState) -> bool>>,
    pub on_render: Option<Box<dyn Fn(&mut Element) -> bool>>,
    pub on_focus: Option<Box<dyn Fn(&mut AppState, usize) -> bool>>,
    pub on_unfocus: Option<Box<dyn Fn(&mut AppState, usize) -> bool>>,
    pub on_tick: Option<Box<dyn Fn(&mut AppState, usize) -> bool>>,
    pub on_select: Option<Box<dyn Fn(&mut AppState, usize) -> bool>>,
    pub on_change: Option<Box<dyn Fn(&mut AppState, String) -> bool>>,
}

