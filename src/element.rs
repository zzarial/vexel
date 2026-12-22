use crate::app::AppState;
use crate::events::Event;
use crate::style::Style;

// фокусная политика элемента: кого трогает мышь и клавиатурный каскад
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusMode {
    None,  // мышь и каскад игнорируют
    Click, // фокус по клику
    Move,  // фокус по наведению (hover)
    Chain, // глобальный хвост каскада: страховочная сеть
}

// каретка инпута: Hidden не рисуем, OnFocus рисуем у сфокусированного
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaretMode {
    OnFocus,
    Hidden,
}

// куда инпут растёт при вводе: layout пересчитывает размер по тексту
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InputExpansion {
    None,
    Down,
    Right,
    RightDown,
}

pub struct Element {
    pub id: String,
    pub index: usize,
    pub data: ElementData,
    pub style: Style,
    pub children: Vec<usize>,
    pub parent: usize,
    pub code: Option<ElementCode>,
    pub focus_mode: FocusMode,
}

impl Element {
    pub(crate) fn new(id: &str, data: ElementData, style: Style) -> Self {
        Self {
            id: id.to_string(),
            index: 0,
            data,
            style,
            children: Vec::new(),
            parent: 0,
            code: None,
            focus_mode: FocusMode::None,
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
        el.focus_mode = FocusMode::Move; // hover двигает фокус; подсветка рамки — через on_focus/on_unfocus
        el
    }
    pub fn button(id: &str, label: &str, style: Style) -> Self {
        let mut el = Self::new(id, ElementData::ButtonData { label: label.to_string() }, style);
        el.focus_mode = FocusMode::Click; // фокус по клику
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
        caret_mode: CaretMode,
        max_width: usize,
        max_height: usize,
        direction_expansion: InputExpansion,
    },
    // список строк. selected = индекс активного элемента: полоса-подсветка
    // на всю ширину строки. навигация list_up/list_down, отрисовка draw_list
    ListData {
        items: Vec<String>,
        selected: usize,
    },
}

// алиасы сигнатур кулбеков: без них каждый Option<Box<dyn Fn(...)>> — простыня
pub type KeyCb = Box<dyn Fn(Event, &mut AppState) -> bool>;      // on_key, on_click
pub type FocusCb = Box<dyn Fn(&mut AppState, usize) -> bool>;    // on_focus, on_unfocus, on_tick, on_select
pub type RenderCb = Box<dyn Fn(&mut Element) -> bool>;           // on_render
pub type ChangeCb = Box<dyn Fn(&mut AppState, String) -> bool>;  // on_change

#[derive(Default)]
pub struct ElementCode {
    pub on_click: Option<KeyCb>,
    pub on_key: Option<KeyCb>,
    pub on_render: Option<RenderCb>,
    pub on_focus: Option<FocusCb>,
    pub on_unfocus: Option<FocusCb>,
    pub on_tick: Option<FocusCb>,
    pub on_select: Option<FocusCb>,
    pub on_change: Option<ChangeCb>,
}

