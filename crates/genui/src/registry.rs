use std::collections::HashMap;
use std::rc::Rc;

use vexel::AppState;

use super::component::{Component, GenEvent};
use super::mount::BuildContext;
use super::templates;

/// Первый элемент должен быть ребёнком курсора и иметь id из `id_for("")`.
/// Сборщик добавляет элементы и настраивает только добавленную ветку.
pub type Builder = fn(&mut BuildContext<'_>, &Component) -> Result<(), String>;
pub type EventHandler = Rc<dyn Fn(&mut AppState, GenEvent)>;

pub struct Registry {
    map: HashMap<&'static str, (Builder, bool)>,
    pub(crate) on_event: Option<EventHandler>,
}

impl Registry {
    pub fn new() -> Self {
        let mut r = Self { map: HashMap::new(), on_event: None };
        r.insert_container("card", templates::card);
        r.insert("text", templates::text);
        r.insert("stat", templates::stat);
        r.insert("bar", templates::bar);
        r.insert("button", templates::button);
        r.insert("checkbox", templates::checkbox);
        r.insert("input", templates::input);
        r.insert("pair", templates::pair);
        r.insert("divider", templates::divider);
        r.insert("badge", templates::badge);
        r.insert("todo", templates::todo);
        r.insert("diagram", templates::diagram);
        r.insert("quiz", templates::quiz);
        super::panels::register(&mut r);
        super::charts::register(&mut r);
        r.insert("tree", super::navigation::tree);
        r.insert("filter_list", super::navigation::filter_list);
        r.insert("confirm", super::conversation::confirm);
        r.insert("timeline", super::conversation::timeline);
        r.insert("diff", super::conversation::diff);
        r.insert("table", super::data_views::table);
        r.insert("heatmap", super::data_views::heatmap);
        r.insert("slider", super::slider::build);
        r
    }

    pub fn insert(&mut self, name: &'static str, builder: Builder) {
        self.map.insert(name, (builder, false));
    }

    pub fn insert_container(&mut self, name: &'static str, builder: Builder) {
        self.map.insert(name, (builder, true));
    }

    /// Вызывает обработчик приложения при действиях с добавленными виджетами.
    pub fn on_event(&mut self, handler: impl Fn(&mut AppState, GenEvent) + 'static) {
        self.on_event = Some(Rc::new(handler));
    }

    pub fn event_handler(&self) -> Option<&EventHandler> {
        self.on_event.as_ref()
    }

    pub(super) fn get(&self, name: &str) -> Option<(Builder, bool)> {
        self.map.get(name).copied()
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}
