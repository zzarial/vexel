mod component;
mod mount;
mod parser;
mod registry;
mod templates;

pub use component::{Component, ComponentData, GenEvent};
pub use mount::{BuildContext, mount};
pub use parser::GenError;
pub use registry::{Builder, EventHandler, Registry};
pub(crate) use templates::checkbox_element;
