pub mod events;
pub mod layout;
pub mod render;

mod app;
mod element;
mod input;
mod list;
mod style;

// розетка: типы переехали в модули, но публичный API остаётся доступным
// и как vexel::Element, и как crate::Element — consumers не ломаются
pub use app::{install_panic_hook, AppState};
pub use element::{clone_element, Element, ElementCode, ElementData};
pub use events::Event;
pub use style::{
    Align, Border, Color, NamedColor, Palette, Position, Rgb, Style, TextStyle, Theme,
};
