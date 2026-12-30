//! Поток Markdown для одного контейнера сообщения. См. `examples/markdown_test.rs`.
mod inline;
mod parser;
mod table;

use std::cell::Cell;
use std::io;
use std::sync::{Arc, Mutex, Weak, mpsc};

use vexel_genui::{GenError, Registry, checkbox_element};
use vexel::{AppState, Border, Color, Element, NamedColor, Style, TextStyle};
use parser::{Block, Kind, Parser};

type Pending = Mutex<Option<Block>>;

pub struct MdStream {
    parser: Parser,
    blocks: mpsc::Sender<Arc<Pending>>,
    pending: Weak<Pending>,
}

pub struct MdInbox {
    blocks: mpsc::Receiver<Arc<Pending>>,
    errors: mpsc::Sender<Vec<GenError>>,
    current: Cell<Option<(usize, usize)>>,
}

impl MdStream {
    /// Возвращает отправителя, очередь для UI и получателя ошибок с номерами строк от единицы.
    pub fn new() -> (Self, MdInbox, mpsc::Receiver<Vec<GenError>>) {
        let (blocks, receiver) = mpsc::channel();
        let (errors, diagnostics) = mpsc::channel();
        let stream = Self { parser: Parser::default(), blocks, pending: Weak::new() };
        (stream, MdInbox { blocks: receiver, errors, current: Cell::new(None) }, diagnostics)
    }

    pub fn feed(&mut self, chunk: &str) -> io::Result<()> {
        if chunk.is_empty() {
            return Ok(());
        }
        self.parse(chunk, false)
    }

    /// Завершает последнюю строку. Незакрытый `vex` даёт ошибку на строке открытия.
    pub fn finish(mut self) -> io::Result<()> {
        self.parse("", true)
    }

    fn parse(&mut self, chunk: &str, end: bool) -> io::Result<()> {
        let mut result = Ok(());
        self.parser.feed(chunk, end, |block| {
            // До следующего тика достаточно одной версии растущего абзаца.
            if let Some(pending) = self.pending.upgrade() {
                let mut slot = pending.lock().unwrap();
                if slot.as_ref().is_some_and(|old| old.line == block.line) {
                    *slot = Some(block);
                    return;
                }
            }
            let pending = Arc::new(Mutex::new(Some(block)));
            self.pending = Arc::downgrade(&pending);
            if self.blocks.send(pending).is_err() {
                result = Err(io::Error::new(io::ErrorKind::BrokenPipe, "очередь Markdown закрыта"));
            }
        });
        result
    }
}

impl MdInbox {
    /// Вызывается из `on_tick` с одним и тем же контейнером для всего сообщения.
    pub fn drain(&self, app: &mut AppState, parent: usize, registry: &Registry) {
        let (cursor, prev) = (app.cursor, app.prev);
        for pending in self.blocks.try_iter() {
            let block = pending.lock().unwrap().take().unwrap();
            if parent >= app.elements.len() {
                let _ = self.errors.send(vec![GenError {
                    line: block.line,
                    message: format!("родитель {parent} отсутствует"),
                }]);
                continue;
            }
            let id = format!("@md.{parent}.{}", block.line);
            let index = self
                .current
                .get()
                .filter(|&(line, index)| {
                    line == block.line
                        && app.elements.get(index).is_some_and(|element| element.id == id)
                })
                .map_or(app.elements.len(), |(_, index)| index);
            let errors = match block.kind {
                Kind::Widget(body) => mount_widget(app, parent, registry, block.line, &body),
                Kind::Unclosed => vec![GenError {
                    line: block.line,
                    message: "незакрытый блок vex".into(),
                }],
                kind => {
                    let element = build(&id, kind, index, registry);
                    upsert(app, parent, index, element, block.gap);
                    self.current.set(Some((block.line, index)));
                    continue;
                }
            };
            if !errors.is_empty() {
                let message = errors
                    .iter()
                    .map(|error| format!("Строка {} — {}", error.line, error.message))
                    .collect::<Vec<_>>()
                    .join("\n");
                let element = Element::label(
                    &id,
                    &message,
                    Style { color: Color::Named(NamedColor::Muted), ..Default::default() },
                );
                upsert(app, parent, index, element, block.gap);
                let _ = self.errors.send(errors);
            }
        }
        (app.cursor, app.prev) = (cursor, prev);
    }
}

fn mount_widget(
    app: &mut AppState,
    parent: usize,
    registry: &Registry,
    line: usize,
    body: &str,
) -> Vec<GenError> {
    let before = app.elements.len();
    let children = app.elements[parent].children.len();
    let program = format!("::vexel\n{body}::end");
    let Err(mut errors) = registry.mount(app, parent, &program) else {
        return Vec::new();
    };
    // GenUI допускает частичный успех, а один Markdown-фенс монтируется целиком.
    for index in before..app.elements.len() {
        app.set_scrollable(index, false);
    }
    app.elements.truncate(before);
    app.elements[parent].children.truncate(children);
    for error in &mut errors {
        error.line = line + error.line.saturating_sub(1);
    }
    errors
}

fn upsert(app: &mut AppState, parent: usize, index: usize, mut element: Element, gap: bool) {
    element.style.margin = u16::from(gap);
    if index < app.elements.len() {
        element.index = index;
        app.update_element(element);
    } else {
        app.cursor = parent;
        app.push_child(element);
    }
    app.dirty = true;
}

fn build(id: &str, kind: Kind, index: usize, registry: &Registry) -> Element {
    let mut style = Style::default();
    let text = match kind {
        Kind::Paragraph(text) => text,
        Kind::Heading(level, text) => {
            use NamedColor::*;
            let headings = [BrightCyan, BrightBlue, BrightMagenta, Cyan, Blue, Magenta];
            style.color = Color::Named(headings[level - 1]);
            style.text_style = TextStyle::Bold;
            text
        }
        Kind::Quote(text) => {
            style.color = Color::Named(NamedColor::BrightBlack);
            style.text_style = TextStyle::Italic;
            text
        }
        Kind::Item(indent, text) => {
            style.x = indent.min(i16::MAX as usize) as i16;
            text
        }
        Kind::Checkbox(indent, checked, label) => {
            let handler = registry.event_handler().cloned();
            let mut element =
                checkbox_element(id.into(), &label, checked, index, move |app, event| {
                    if let Some(handler) = &handler {
                        handler(app, event);
                    }
                });
            element.style.x = indent.min(i16::MAX as usize) as i16;
            return element;
        }
        Kind::Rule => {
            style.height = Some(1);
            style.border = Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) });
            return Element::label(id, "", style);
        }
        Kind::Code(text) => {
            style.color = Color::Named(NamedColor::BrightWhite);
            text
        }
        Kind::Table(table) => return table.element(id),
        Kind::Widget(_) | Kind::Unclosed => unreachable!(),
    };
    let mut element = Element::rich_text(id, text, style);
    element.class = "@markdown".into();
    element
}
