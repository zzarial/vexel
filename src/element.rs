use crate::app::AppState;
use crate::events::Event;
use crate::style::{Color, Style, TextStyle};
use std::ops::Range;
use std::rc::Rc;

use crate::{layout::Rect, render::{Cell, DotLayer}, style::Theme};

pub type Paint = Rc<dyn Fn(u16, u16, &mut dyn FnMut(u16, u16, Cell))>;
pub type LayeredPaint = Rc<dyn Fn(u16, u16, &Theme, &mut dyn FnMut(u16, u16, Cell, Option<DotLayer>))>;
pub type PointerCb = Rc<dyn Fn(Event, &mut AppState, Rect)>;

pub struct Element {
    pub id: String,
    pub index: usize,
    pub data: ElementData,
    pub style: Style,
    pub children: Vec<usize>,
    pub parent: usize,
    pub code: Option<ElementCode>,
    pub focus_mode: FocusMode,
    pub class: String,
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
            class: String::new(),
        }
    }
  
    pub fn text(id: &str, text: &str, style: Style) -> Self {
        Self::new(id, ElementData::TextData(text.to_string()), style)
        
    }
    pub fn rich_text(id: &str, text: RichText, style: Style) -> Self {
        Self::new(id, ElementData::RichTextData(text), style)
    }
    pub fn label(id: &str, text: &str, style: Style) -> Self {
        Self::new(id, ElementData::LabelData(text.to_string()), style)
    }
    /// Paints cells using coordinates relative to the element's content area.
    pub fn canvas(
        id: &str,
        style: Style,
        paint: impl Fn(u16, u16, &mut dyn FnMut(u16, u16, Cell)) + 'static,
    ) -> Self {
        Self::new(id, ElementData::CanvasData(Rc::new(paint)), style)
    }
    pub fn pair(id: &str, label: &str, value: &str, style: Style) -> Self {
        Self::new(id, ElementData::PairData {
            label: label.to_owned(),
            value: value.to_owned(),
        }, style)
    }
    pub fn container(id: &str, style: Style) -> Self {
        Self::new(id, ElementData::BoxData { is_rounded: false }, style)
    }
    /// Автоматически переносит детей на следующую строку, когда колонкам тесно.
    pub fn grid(id: &str, max_columns: u16, min_column_width: u16, style: Style) -> Self {
        Self::new(id, ElementData::GridData { max_columns, min_column_width }, style)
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
        class: el.class.clone(),
    }
  }

#[derive(Clone)]
pub enum ElementData {
    BoxData { is_rounded: bool },
    GridData { max_columns: u16, min_column_width: u16 },
    TextData(String),
    RichTextData(RichText),
    LabelData(String),
    CanvasData(Paint),
    LayeredCanvasData(LayeredPaint),
    PairData { label: String, value: String },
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

#[derive(Clone, Default, PartialEq)]
pub struct RichText {
    pub text: String,
    /// Non-overlapping spans in ascending order.
    pub spans: Vec<TextSpan>,
}

#[derive(Clone, PartialEq)]
pub struct TextSpan {
    /// Half-open range in characters of `RichText::text`.
    pub range: Range<usize>,
    pub style: TextStyle,
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub strike: bool,
}

impl ElementData {
    pub(crate) fn flowing_text(&self) -> Option<&str> {
        match self {
            Self::TextData(text) => Some(text),
            Self::RichTextData(text) => Some(&text.text),
            _ => None,
        }
    }
}

// алиасы сигнатур кулбеков: без них каждый Option<Box<dyn Fn(...)>> — простыня
pub type KeyCb = Box<dyn Fn(Event, &mut AppState) -> bool>;      // on_key, on_click
pub type FocusCb = Box<dyn Fn(&mut AppState, usize) -> bool>;    // on_focus, on_unfocus, on_tick, on_select
pub type RenderCb = Box<dyn Fn(&mut Element) -> bool>;           // on_render
pub type ChangeCb = Box<dyn Fn(&mut AppState, String) -> bool>;  // on_change

#[derive(Default)]
pub struct ElementCode {
    pub on_click: Option<KeyCb>,
    /// Receives clicks and drags with the element's full layout rectangle.
    pub on_pointer: Option<PointerCb>,
    pub on_key: Option<KeyCb>,
    pub on_render: Option<RenderCb>,
    pub on_focus: Option<FocusCb>,
    pub on_unfocus: Option<FocusCb>,
    pub on_tick: Option<FocusCb>,
    pub on_select: Option<FocusCb>,
    pub on_change: Option<ChangeCb>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusMode {
    None,  // мышь и каскад игнорируют
    Click, // фокус по клику
    Move,  // фокус по наведению (hover)
    Chain, // глобальный хвост каскада: страховочная сеть
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaretMode {
    OnFocus,
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InputExpansion {
    None,
    Down,
    Right,
    RightDown,
}
