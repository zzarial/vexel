pub mod events;
pub mod layout;
pub mod render;

use std::collections::HashMap;

pub struct AppState {
    pub elements: Vec<Element>,
    pub cursor: usize,
    pub focused: usize,
    pub prev: usize,
    pub theme: Theme,
    pub overlay: Option<usize>, // modal
    pub dirty: bool,            // экран менялся: true -> рисуем кадр, false -> спим
    pub anchor: Option<(usize, u16)>,
    pub head: Option<(usize, u16)>,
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
        };
        let root_index = root.index;
        Self {
            elements: vec![root],
            cursor: root_index,
            focused: root_index,
            prev: root_index,
            theme: Theme::default(),
            overlay: None,
            dirty: true,
            anchor: None,
            head: None,
        }
    }


    pub fn push_child(&mut self, mut element: Element) {
        let idx = self.elements.len();
        element.index = idx;
        element.parent = self.cursor;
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
    pub fn update_element(&mut self, mut element: Element) {
        let idx = element.index;
        let Some(slot) = self.elements.get_mut(idx) else { return };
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

    // диапазон выделения (старт, конец) для элемента el.
    // якорь и голова в одном элементе; head может стоять левее якоря -> min/max.
    // конец зажимается эффективной длиной: хвостовые пробелы не выделяются
    pub fn sel_range(&self, el: usize) -> Option<(usize, usize)> {
        match (self.anchor, self.head) {
            (Some((ea, a)), Some((eh, b))) if ea == eh && ea == el => {
                let end = b.max(a) as usize;
                let end = end.min(self.elements.get(el).map_or(0, |e| e.data.selectable_len()));
                Some((a.min(b) as usize, end))
            }
            _ => None,
        }
    }
}

pub struct Element {
    pub id: String,
    pub index: usize,
    pub data: ElementData,
    pub style: Style,
    pub children: Vec<usize>,
    pub parent: usize,
    pub code: Option<ElementCode>,
}

impl Element {
    fn new(id: &str, data: ElementData, style: Style) -> Self {//custom
        Self {
            id: id.to_string(),
            index: 0,
            data,
            style,
            children: Vec::new(),
            parent: 0,
            code: None,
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
        Self::new(id, ElementData::BoxData { is_rounded: true }, style)
    }
    pub fn button(id: &str, label: &str, style: Style) -> Self {
        Self::new(id, ElementData::ButtonData { label: label.to_string() }, style)
    }
    pub fn input(id: &str, placeholder: &str, expansion: u8, style: Style) -> Self {
        Self::new(id, ElementData::InputData {
            placeholder: placeholder.to_string(),
            value: String::new(),
            caret: 0,
            caret_mode: 1,
            max_width: 10,
            max_height: 4,
            direction_expansion: expansion as i8,
        }, style)
    }
    pub fn style_x(&self) -> u16 {
        self.style.x.max(0) as u16
    }
    pub fn style_y(&self) -> u16 {
        self.style.y.max(0) as u16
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
    }
  }

// паника при ошибке в кулбеке
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::cursor::Show);
        default_hook(info);
    }));
}


pub struct ElementCode {
    pub on_click: Option<Box<dyn Fn(Event, &mut AppState)>>,
    pub on_key: Option<Box<dyn Fn(Event, &mut AppState)>>,
    pub on_render: Option<Box<dyn Fn(&mut Element)>>,
    pub on_focus: Option<Box<dyn Fn(&mut AppState, usize)>>,
    pub on_unfocus: Option<Box<dyn Fn(&mut AppState, usize)>>,
    pub on_tick: Option<Box<dyn Fn(&mut AppState, usize)>>,
}

impl Default for ElementCode {
    fn default() -> Self {
        Self {
            on_click: None,
            on_key: None,
            on_render: None,
            on_focus: None,
            on_unfocus: None,
            on_tick: None,
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Event {
    Click { x: u16, y: u16 },          // совместимость: диспатч шлёт его колбэкам при клике без выделения
    MouseDown { x: u16, y: u16 },      // зажали кнопку: якорь выделения
    MouseDrag { x: u16, y: u16 },      // тянем с зажатой кнопкой: едет голова
    MouseUp { x: u16, y: u16 },        // отпустили: копирование или клик
    MouseMove { x: u16, y: u16 },      // hover без кнопки: только фокус
    Copy,                              // Ctrl+C: скопировать выделение
    Paste(String),                     // bracketed paste: терминал прислал СОДЕРЖИМОЕ клипборда
    Left,                              // каретка влево
    Right,                             // каретка вправо
    Delete,                            // удалить символ ПОД кареткой
    Key(char),
    Enter,
    Tab,
    Escape,
    Up,
    Down,
    Backspace,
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
        caret_mode: usize,  // 1 выключена | 2 включена, при фокусе не показываем каретку |
                            // 3 зависит от фокуса окна  динамическая
        max_width: usize,
        max_height: usize,
        direction_expansion: i8, // 0 no expansion, 1 down, 2 rigth, 3 rigth + down
    },
}

impl ElementData {
    // ── системное редактирование инпута. каретка = caret, позиция в СИМВОЛАХ
    // (не байтах: кириллица — 2 байта). Всё работает только на InputData,
    // на остальных типах тихий no-op ──

    // вставить символ в позицию каретки
    pub fn input_insert(&mut self, ch: char) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        let mut chars: Vec<char> = value.chars().collect();
        chars.insert(c, ch);
        *value = chars.into_iter().collect();
        *caret = c + 1;
    }

    // стереть символ ПЕРЕД кареткой
    pub fn input_backspace(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        if c == 0 { return; }
        let mut chars: Vec<char> = value.chars().collect();
        chars.remove(c - 1);
        *value = chars.into_iter().collect();
        *caret = c - 1;
    }

    // стереть символ ПОД кареткой (как Forward Delete)
    pub fn input_delete(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        let c = (*caret).min(value.chars().count());
        let mut chars: Vec<char> = value.chars().collect();
        if c < chars.len() { chars.remove(c); }
        *value = chars.into_iter().collect();
    }

    pub fn input_caret_left(&mut self) {
        let ElementData::InputData { caret, .. } = self else { return };
        *caret = caret.saturating_sub(1); // caret: &mut usize, метод сам дернет
    }
    pub fn input_caret_right(&mut self) {
        let ElementData::InputData { value, caret, .. } = self else { return };
        *caret = (*caret + 1).min(value.chars().count());
    }

    // вставить текст в позицию каретки (paste, скрипты, всё что угодно)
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

#[derive(Clone)]
pub struct Style {
    pub x: i16,
    pub y: i16,
    pub width: Option<u16>,  // None = авто: считает measure при рендере
    pub height: Option<u16>, // None = авто
    pub position: Position,
    pub align: Align,
    pub color: Color,
    pub background: Option<Color>,
    pub border: Option<Border>,
    pub text_style: TextStyle,//жирность/курсив/подчёркивание
    pub padding: u16,//внутреннй отсуп
    pub margin: u16,//внешний отсуп
    pub visible: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: None,
            height: None,
            position: Position::Relative,
            align: Align::TopLeft,
            color: Color::WHITE,
            background: None,
            border: None,
            text_style: TextStyle::Normal,
            padding: 0,//внутренний
            margin: 0,
            visible: true,
        }
    }
}

// атрибуты текста: все комбинации 3 флагов (2^3)
#[derive(Clone, Copy, PartialEq, Default)]
pub enum TextStyle {
    #[default]
    Normal,
    Bold,
    Italic,
    Underline,
    BoldItalic,
    BoldUnderline,
    ItalicUnderline,
    BoldItalicUnderline,
}

impl TextStyle {
    pub fn bold(&self) -> bool {
        matches!(self, TextStyle::Bold | TextStyle::BoldItalic | TextStyle::BoldUnderline | TextStyle::BoldItalicUnderline)
    }
    pub fn italic(&self) -> bool {
        matches!(self, TextStyle::Italic | TextStyle::BoldItalic | TextStyle::ItalicUnderline | TextStyle::BoldItalicUnderline)
    }
    pub fn underline(&self) -> bool {
        matches!(self, TextStyle::Underline | TextStyle::BoldUnderline | TextStyle::ItalicUnderline | TextStyle::BoldItalicUnderline)
    }
}

#[derive(Clone)]
pub struct Border {
    pub width: u8,
    pub color: Color,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    Muted,//цвет placeholder
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Rgb(Rgb),
    Named(NamedColor),
}

impl Color {
    pub const WHITE: Color = Color::Named(NamedColor::White);
    pub const BLACK: Color = Color::Named(NamedColor::Black);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Position {
    Relative,
    Absolute,
}

// выравнивание внутри доступной зоны (родителя, а для absolute root — экрана)
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Align {
    #[default]
    TopLeft,
    // по центру зоны, сдвиг из style.x/y применяется поверх.
    // absolute центрируется по обеим осям; у relative вертикалью
    // владеет поток, поэтому центр только по горизонтали
    Center,
}

// таблица цветовых оверрайдов. ключа нет -> дефолт
pub type Palette = HashMap<NamedColor, Color>;

pub struct Theme {
    pub background: Color,       // фон всего приложения
    pub palette: Palette,        // юзер переопределяет значения NamedColor
    pub selection_bg: Color,     // фон выделенного текста
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: Color::BLACK,
            palette: Palette::new(),
            selection_bg: Color::Rgb(Rgb { r: 45, g: 90, b: 150 }),
        }
    }
}

impl Theme {
    //NamedColor: юзерская палитра -> сам NamedColor как Color
    pub fn color(&self, c: NamedColor) -> Color {
        *self.palette.get(&c).unwrap_or(&Color::Named(c))
    }

    // приглушённая в2wерсия цвета
    pub fn muted(&self, c: Color) -> Color {
        blend(self.to_rgb(c, 128), Rgb { r: 255, g: 255, b: 255 })
    }

    // named проходит через палитру; палитра вернула named -> fallback-серый
    fn to_rgb(&self, c: Color, fallback: u8) -> Rgb {
        match c {
            Color::Rgb(rgb) => rgb,
            Color::Named(n) => match self.color(n) {
                Color::Rgb(rgb) => rgb,
                Color::Named(_) => Rgb { r: fallback, g: fallback, b: fallback },
            },
        }
    }
}

// среднее двух цветов покомпонентно
pub(crate) fn blend(a: Rgb, b: Rgb) -> Color {
    Color::Rgb(Rgb {
        r: ((a.r as u16 + b.r as u16) / 2) as u8,
        g: ((a.g as u16 + b.g as u16) / 2) as u8,
        b: ((a.b as u16 + b.b as u16) / 2) as u8,
    })
}

