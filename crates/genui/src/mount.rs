use vexel::AppState;

use super::parser::{GenError, Record, parse};
use super::registry::{EventHandler, Registry};

pub struct BuildContext<'a> {
    pub app: &'a mut AppState,
    pub on_event: &'a Option<EventHandler>,
    id: &'a str,
}

impl BuildContext<'_> {
    pub fn id_for(&self, suffix: &str) -> String {
        if suffix.is_empty() {
            self.id.to_owned()
        } else {
            format!("{}.{suffix}", self.id)
        }
    }
}

/// Добавляет элементы из завершённых блоков `::vexel` в контейнер.
/// Ошибки отдельных записей возвращаются после добавления корректных записей.
pub fn mount(app: &mut AppState, parent: usize, source: &str) -> Result<(), Vec<GenError>> {
    Registry::new().mount(app, parent, source)
}

impl Registry {
    /// Добавляет элементы с учётом зарегистрированных сборщиков и обработчика.
    pub fn mount(&self, app: &mut AppState, parent: usize, source: &str) -> Result<(), Vec<GenError>> {
        if parent >= app.elements.len() {
            return Err(vec![GenError { line: 0, message: format!("родитель {parent} отсутствует") }]);
        }
        let (records, mut errors) = parse(source);
        let mut open_card = None;
        let mut auto = 0usize;
        for record in records {
            let Record::Component(component) = record else {
                open_card = None;
                continue;
            };
            let name = component.data.useplate();
            let result = (|| {
                let (build, container) = self.get(name)
                    .ok_or_else(|| format!("{name}: неизвестный шаблон"))?;
                let id = match &component.id {
                    Some(id) => {
                        check_id(app, name, id)?;
                        id.clone()
                    }
                    None => loop {
                        auto += 1;
                        let id = format!("@{auto}");
                        if app.find_id(&id).is_none() {
                            break id;
                        }
                    },
                };
                let before = app.elements.len();
                let (cursor, prev, dirty) = (app.cursor, app.prev, app.dirty);
                let target = if container { parent } else { open_card.unwrap_or(parent) };
                app.cursor = target;
                let mut context = BuildContext { app, on_event: &self.on_event, id: &id };
                let result = build(&mut context, &component).and_then(|()| {
                    let root = app.elements.get(before)
                        .ok_or_else(|| format!("{name}: билдер не создал ни одного элемента"))?;
                    if root.id != id || root.parent != target {
                        return Err(format!("{name}: первый элемент должен иметь id {id} и быть ребёнком {target}"));
                    }
                    Ok(())
                });
                if let Err(error) = result {
                    for index in before..app.elements.len() {
                        app.set_scrollable(index, false);
                    }
                    app.elements.truncate(before);
                    for element in &mut app.elements {
                        element.children.retain(|&child| child < before);
                    }
                    (app.cursor, app.prev, app.dirty) = (cursor, prev, dirty);
                    return Err(error);
                }
                if container {
                    open_card = Some(before);
                }
                app.dirty = true;
                Ok(())
            })();
            if let Err(message) = result {
                errors.push(GenError { line: component.line, message });
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            errors.sort_by_key(|error| error.line);
            Err(errors)
        }
    }
}

fn check_id(app: &AppState, name: &str, id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err(format!("{name}: пустой id"));
    }
    if id.starts_with('@') || id == "root" {
        return Err(format!("{name}: id {id} зарезервирован"));
    }
    let mut chars = id.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!("{name}: недопустимый id {id}"));
    }
    if app.find_id(id).is_some() {
        return Err(format!("{name}: id {id} занят"));
    }
    Ok(())
}
