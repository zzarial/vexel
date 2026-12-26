use crate::element::Element;
use std::collections::HashMap;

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
    pub padding: u16,//внутренний отступ
    pub margin: u16,//внешний отступ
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

// атрибуты текста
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
    /// Координаты от внутреннего угла родителя. Наследует прокрутку.
    Local,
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

#[derive(Clone, PartialEq)]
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

    // приглушённая версия цвета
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

impl Element {
    pub fn style_x(&self) -> u16 {
        self.style.x.max(0) as u16
    }
    pub fn style_y(&self) -> u16 {
        self.style.y.max(0) as u16
    }
}
