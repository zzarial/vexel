use std::thread;
use std::time::Duration;

use vexel::{AppState, Border, Color, Element, ElementCode, NamedColor, Style, TextStyle};
use vexel_genui::Registry;
use vexel_markdown::MdStream;

const MESSAGE: &str = r#"# Vexel в терминале

**Vexel** собирает интерфейс из *элементов*. У каждого есть `Style`, а у интерактивных элементов — обработчики событий. Текст можно ***выделить мышью*** и скопировать.

> Измени ширину окна. Текст перенесётся, а карточки сдвинутся вместе с ним.

| Элемент | Что хранит | Строк |
| --- | --- | ---: |
| **Заголовок** | Название раздела | 1 |
| `RichText` | Текст и оформление | 2 |

## Как строится экран
1. Создай `AppState`.
2. Добавь элементы в дерево.
   - Контейнер задаёт доступную ширину.
   - Внутри могут быть кнопки, поля ввода и списки.
3. Запусти `app.run()`.

```vex
card title="Попробуй в этом окне"
todo id=md_steps items="Прокрутить текст|Выделить фразу|Сменить тему"
```

### Минимальное приложение на Rust
```rust
use vexel::{AppState, Element, Style};

fn main() -> std::io::Result<()> {
    // Две строки под заголовок
    let style = Style { height: Some(2), ..Default::default() };
    let mut app = AppState::new();
    app.push_child(Element::text("hello", "Привет, Vexel!", style));
    app.run()
}
```

#### Что уходит в терминал
При каждом обновлении Vexel отправляет ~~весь кадр~~ **изменившиеся ячейки**. В каждой хранится символ, цвет, фон и начертание.

```vex
card title="Проверка знаний"
quiz id=md_quiz question="Что хранит дерево элементов?" options="Buffer|AppState|Theme" correct=2 explanation="В AppState элементы связаны индексами."
```

### Одно событие на разных языках
**JSON** · пользователь отметил задачу в карточке.
```json
{
  "id": "md_steps.item1",
  "action": "toggle",
  "value": "true"
}
```

**Python** · считаем выполненные задачи.
```python
def count_done(events):
    # Последнее значение каждого флажка
    state = {}
    for event in events:
        if event["action"] == "toggle":
            state[event["id"]] = event["value"] == "true"
    return sum(state.values())
```

**JavaScript** · формируем подпись для счётчика.
```js
function progress(done, total = 3) {
    const percent = Math.round(100 * done / total);
    return `Готово: ` + percent + "%";
}
```

**TypeScript** · описываем событие.
```ts
interface ToggleEvent {
    id: string;
    action: "toggle";
    value: "true" | "false";
}
```

**Bash** · запускаем витрину.
```bash
example=markdown_test
echo "Запуск Vexel"
cargo run --example "$example"
```

---

##### Проверь оформление
- [x] Жирный и курсив показаны выше
- [ ] Переключить палитру в панели тем
- [ ] Нажать на этот флажок

###### Разметка и код
Маркеры можно экранировать: \*звёздочки\*.\
Внутри кода они сохраняются: `**текст**` и `` `пример` ``.

Документация
------------
[Устройство Vexel](docs/architecture.md) и <https://docs.rs/crossterm>.
"#;

fn build(app: &mut AppState) {
    app.cursor = 0;
    app.push_child(Element::label(
        "md_title",
        "Markdown и GenUI · прокрутка колесом",
        Style {
            margin: 1,
            height: Some(1),
            x: 1,
            text_style: TextStyle::Bold,
            ..Default::default()
        },
    ));
    app.push_sibling(Element::label(
        "md_status",
        "",
        Style {
            height: Some(1),
            color: Color::Named(NamedColor::Danger),
            ..Default::default()
        },
    ));
    app.push_sibling(Element::container(
        "md_message",
        Style {
            padding: 1,
            border: Some(Border {
                width: 1,
                color: Color::Named(NamedColor::BrightCyan),
            }),
            ..Default::default()
        },
    ));
    let parent = app.cursor;
    app.set_scrollable(parent, true);

    let (mut stream, inbox, errors) = MdStream::new();
    let registry = Registry::new();
    app.elements[parent].code = Some(ElementCode {
        on_tick: Some(Box::new(move |app, index| {
            inbox.drain(app, index, &registry);
            for group in errors.try_iter() {
                for error in group {
                    app.set_text(
                        "md_status",
                        &format!("Строка {} — {}", error.line, error.message),
                    );
                }
            }
            false
        })),
        ..Default::default()
    });
    thread::spawn(move || {
        let mut chars = MESSAGE.chars();
        loop {
            let chunk: String = chars.by_ref().take(12).collect();
            if chunk.is_empty() {
                return stream.finish();
            }
            stream.feed(&chunk)?;
            thread::sleep(Duration::from_millis(45));
        }
    });
}

fn main() -> std::io::Result<()> {
    let mut app = AppState::new();
    build(&mut app);
    app.run()
}
