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
    Text,
    Muted,
    Surface,
    Outline,
    Accent,
    Success,
    Warning,
    Danger,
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
        use NamedColor::*;
        if let Some(&color) = self.palette.get(&c) { return color; }
        let background = self.base_rgb(self.background);
        let light = is_light(background);
        let fallback = match c {
            Text | Muted => return self.ink_on(c, self.background),
            Surface => return mix(background, ink(background), 18),
            Outline => return mix(background, ink(background), 40),
            Accent => (BrightCyan, Cyan),
            Success => (BrightGreen, Green),
            Warning => (BrightYellow, Yellow),
            Danger => (BrightRed, Red),
            _ => return Color::Named(c),
        };
        self.palette.get(&fallback.0).copied()
            .unwrap_or(Color::Named(if light { fallback.1 } else { fallback.0 }))
    }

    pub(crate) fn ink_on(&self, role: NamedColor, background: Color) -> Color {
        if let Some(&color) = self.palette.get(&role) { return color; }
        let base = self.base_rgb(if background == self.background {
            background
        } else if let Color::Named(role @ (NamedColor::Surface | NamedColor::Outline
            | NamedColor::Accent | NamedColor::Success | NamedColor::Warning | NamedColor::Danger)) = background {
            self.color(role)
        } else {
            background
        });
        if role == NamedColor::Muted {
            mix(base, ink(base), 65)
        } else {
            Color::Rgb(ink(base))
        }
    }

    /// Resolves palette roles to RGB for drawing pixels.
    pub fn resolved_rgb(&self, color: Color) -> Rgb {
        self.base_rgb(match color {
            Color::Named(role) => self.color(role),
            color => color,
        })
    }

    fn base_rgb(&self, color: Color) -> Rgb {
        use NamedColor::*;
        let color = match color {
            Color::Named(n) => self.palette.get(&n).copied().unwrap_or(color),
            _ => color,
        };
        let (r, g, b) = match color {
            Color::Rgb(rgb) => return rgb,
            Color::Named(Black) => (0, 0, 0),
            Color::Named(Red) => (128, 0, 0),
            Color::Named(Green) => (0, 128, 0),
            Color::Named(Yellow) => (128, 128, 0),
            Color::Named(Blue) => (0, 0, 128),
            Color::Named(Magenta) => (128, 0, 128),
            Color::Named(Cyan) => (0, 128, 128),
            Color::Named(White) => (220, 220, 220),
            Color::Named(BrightBlack) => (105, 105, 105),
            Color::Named(BrightRed) => (255, 0, 0),
            Color::Named(BrightGreen) => (0, 255, 0),
            Color::Named(BrightYellow) => (255, 255, 0),
            Color::Named(BrightBlue) => (60, 100, 255),
            Color::Named(BrightMagenta) => (255, 0, 255),
            Color::Named(BrightCyan) => (0, 255, 255),
            Color::Named(BrightWhite) => (255, 255, 255),
            Color::Named(_) => (0, 0, 0),
        };
        Rgb { r, g, b }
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

fn is_light(Rgb { r, g, b }: Rgb) -> bool {
    let square = |channel| u32::from(channel) * u32::from(channel);
    299 * square(r) + 587 * square(g) + 114 * square(b) >= 13_000_000
}

fn ink(background: Rgb) -> Rgb {
    let c = if is_light(background) { 18 } else { 240 };
    Rgb { r: c, g: c, b: c }
}

fn mix(background: Rgb, foreground: Rgb, amount: u16) -> Color {
    let channel = |bg, fg| ((u16::from(bg) * (100 - amount) + u16::from(fg) * amount) / 100) as u8;
    Color::Rgb(Rgb {
        r: channel(background.r, foreground.r),
        g: channel(background.g, foreground.g),
        b: channel(background.b, foreground.b),
    })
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
