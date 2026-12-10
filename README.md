# Vexel

TUI-библиотека на Rust под AI-агентов. Узкий инструмент, не универсальный фреймворк.

## Сборка / запуск

```bash
cargo check
cargo run --example test   
```

## Ядро

Плоское дерево: `Vec<Element>`, связи — индексы (`children: Vec<usize>`, `parent: usize`), root всегда 0.

```text
AppState
├── elements: Vec<Element>
├── cursor: usize          // куда упадёт следующий push_child
├── focused: usize         // кому идут клавиши
├── prev: usize            // для back_cursor
└── theme: Theme           // фон + палитра оверрайдов NamedColor

Element
├── id: String
├── index: usize
├── data: ElementData      // BoxData | TextData | ButtonData | InputData
├── style: Style
├── children: Vec<usize>
├── parent: usize
└── code: Option<ElementCode>  // on_click / on_key / on_render

Style
├── x: i16, y: i16
├── width: u16, height: u16
├── position: Position     // realetive/absolute
├── color / background / border
├── text_style: TextStyle  // bold/italic/underline
├── padding / margin
└── visible: bool
```


## Layout

Один проход `measure_tree` до отрисовки: дерево обходится сверху вниз, каждый
элемент получает свой `Rect` (таблица по индексам). draw-фаза ничего не считает —
только читает готовый Rect.

- вертикальный поток: дети контейнера стекаются от верха его контентной зоны,
  `style.y` у relative не работает; `style.x` — горизонтальный сдвиг внутри строки
- ширина/высота: `Some` → clamp по доступной зоне, `None` → вся доступная зона
  (fill)
- окно меньше задуманного: размер зажимается по остатку места (зона минус
  сдвиг элемента) — box уменьшается, пока влезает хоть частично,
  и исчезает, когда места нет совсем; не обрезается экраном
- `absolute` — аварийный люк: свои координаты от угла экрана, из потока исключён
- input растёт по контенту (`direction_expansion`), размер считает layout,
  соседи в потоке уезжают вниз вместе с ним

## Renderer

Двойная буферизация: кадр собирается в памяти (`Buffer`), diff против прошлого кадра, в stdout уезжают только изменённые ячейки. `Rect`-таблица приходит из layout — по ней `hit_test` находит элемент под кликом (идёт с конца, последний нарисованный сверху).

## Events

crossterm → `Event` (Click/Key/Enter/Tab/Escape/Up/Down/Backspace) → `dispatch`. Click идёт в элемент под курсором мыши (hit_test), остальное — в `app.focused`.

## Модалка (overlay)

`app.overlay = Some(index)` — элемент считается модалкой: клик мимо его поддерева
закрывает её (`events::close_overlay`: скрыть поддерево, снять фокус). Закрыть
можно и вручную из любого колбэка. Покадровые таймеры: `events::tick(&mut app)`
зовуётся каждый кадр главного цикла и вызывает `on_tick` у всех элементов,
включая скрытые. Паника в колбэке не оставляет терминал сломанным
(`vexel::install_panic_hook` в main).
