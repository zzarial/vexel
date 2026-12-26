# Работа со стилями

Конструкторы элементов Vexel принимают `Style`. Повторяющиеся стили удобно хранить в отдельном Rust-модуле и возвращать из обычных функций.

**`src/styles.rs`**

```rust
use vexel::{Color, NamedColor, Style};

pub fn action_button() -> Style {
    Style {
        width: Some(18),
        height: Some(3),
        color: Color::Named(NamedColor::BrightCyan),
        ..Style::default()
    }
}
```

**`src/main.rs`**

```rust
mod styles;

use vexel::{AppState, Element};

fn main() -> std::io::Result<()> {
    let mut app = AppState::new();
    app.push_child(Element::button("open", "Открыть", styles::action_button()));
    app.run()
}
```

`..Style::default()` заполняет остальные поля значениями Vexel. Изменения в `styles.rs` применяются после пересборки приложения. В демо один [стиль кнопки](../examples/test/styles.rs) используется с разной шириной и горизонтальным отступом.

## Позиционирование

`Position::Relative` размещает элемент в потоке. `Position::Local` задаёт координаты внутри родителя и прокручивается вместе с ним. Такой элемент не увеличивает высоту потока, поэтому размер области задаётся родителю. `Position::Absolute` позволяет закрепить элемент на экране независимо от прокрутки.

## Классы

Для элементов с одинаковым оформлением можно зарегистрировать общий `Style` и задать класс перед добавлением элемента:

```rust
app.set_class_style("note", Style { x: 1, ..Style::default() });
let mut text = Element::text("intro", "Введение", Style::default());
text.class = "note".into();
app.push_child(text);
```

Стиль класса заменяет весь `Style` элемента при добавлении. Повторный вызов `set_class_style` обновляет и элементы, которые уже есть в дереве. Текстовые элементы одного класса в обычном потоке общего контейнера можно выделить мышью за один проход. При копировании между ними добавляется перенос строки.
