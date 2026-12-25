# Vexel

TUI-библиотека на Rust под AI-агентов. Узкий инструмент, не универсальный фреймворк.

## Сборка / запуск

```bash
cargo check
cargo run --example test
```

## Пакеты иконок

В `icons.toml` укажи ID пака, семейство шрифта и иконки. Коды из области Unicode для частного использования закрепляются за иконками, поэтому при добавлении SVG существующие коды стоит сохранять.

```toml
[pack]
id = "my-app"
family = "My App Icons"

[icons.folder]
codepoint = "U+E100"
svg = "folder.svg"
```

Для готового шрифта добавь `font = "icons.ttf"` в `[pack]` и убери поля `svg`. Поддерживаются TTF и OTF с одним начертанием. Для сборки из SVG используй монохромные контуры с `viewBox`. Текст, встроенные изображения и градиенты перед экспортом нужно заменить контурами.

```bash
python3 tools/vexel_icons.py run --manifest examples/icon_pack/icons.toml -- cargo run --example test
```

`run --manifest` собирает пакет во временном каталоге и очищает его после закрытия окна. Чтобы сохранить пакет и сгенерированный Rust-каталог, используй `build`:

```bash
python3 tools/vexel_icons.py build examples/icon_pack/icons.toml --out target/demo-icons
python3 tools/vexel_icons.py run --pack target/demo-icons -- cargo run --example test
```

Подключи сгенерированный `catalog.rs` как модуль приложения и используй его `ICONS`:

```rust
let folder = catalog::ICONS.resolve("folder")?;
let label = format!("{folder} Открыть");
let button = Element::button("open", label.trim_start(), Style::default());
```

Если шрифт недоступен, `resolve` возвращает пустую строку для известной иконки. Для каталогов, сгенерированных предыдущей версией утилиты, пересобери пак и обнови `catalog.rs`.

Сборка требует Python 3.11+, Fontconfig и, для SVG, FontForge с поддержкой Python. Утилита `run` открывает отдельный экземпляр Kitty под Linux, подключает шрифты и передаёт приложению список активных паков в `VEXEL_ICON_PACKS`. Можно передать `--pack` несколько раз, если коды символов между паками различаются.

### Иконки в foot

Если шрифт пака установлен и доступен Fontconfig, сгенерированный каталог подхватывает его автоматически при обычном запуске приложения в foot. После установки нового шрифта открой новое окно foot, чтобы терминал обновил список шрифтов.

### Иконки в уже открытом Kitty

Если `Vexel Demo Icons` установлен через Fontconfig, его можно подключить в `kitty.conf`:

```conf
symbol_map U+E100 Vexel Demo Icons
narrow_symbols U+E100 1
env VEXEL_ICON_PACKS=vexel-demo
```

`symbol_map` выбирает шрифт для символа папки, а `narrow_symbols` отводит ему одну ячейку. После перезагрузки конфига через `Ctrl+Shift+F5` открой новую вкладку, чтобы новая оболочка получила `VEXEL_ICON_PACKS`.

В старой вкладке с уже применённым `symbol_map` можно запустить демо с переменной только на время команды:

```bash
VEXEL_ICON_PACKS=vexel-demo cargo run --example test
```

Чтобы проверить глиф папки отдельно от приложения, выполни `printf '\uE100\n'` в Kitty. Если приложение уже знает, что терминал настроен, оно может явно включить глифы через `ICONS.with_font(true)`.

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

Двойная буферизация: кадр собирается в памяти (`Buffer`), diff против прошлого кадра, в stdout уезжают только изменённые ячейки. `hit_test` проверяет видимые прямоугольники в обратном порядке отрисовки.

## Events

crossterm преобразует события терминала в `Event`, затем `dispatch` направляет их в обработчики. Клавиши идут через каскад фокуса, мышь использует `hit_test`.

## Вертикальная прокрутка

Задай контейнеру высоту и вызови `app.set_scrollable(index, true)`. Его относительные дочерние элементы раскладываются по высоте содержимого. Видна только часть внутри рамки и отступов контейнера. Абсолютные элементы сохраняют экранные координаты и обрезаются по той же видимой области.

`Event::Scroll { x, y, delta }` прокручивает ближайший контейнер под мышью на `delta` строк. Положительное значение двигает содержимое вверх, открывая следующие строки. На границе событие поднимается к родительскому контейнеру. Фокус и выделенные позиции сохраняются.

## Модалка (overlay)

`app.overlay = Some(index)` — элемент считается модалкой: клик мимо его поддерева
закрывает её (`events::close_overlay`: скрыть поддерево, снять фокус). Закрыть
можно и вручную из любого колбэка. Покадровые таймеры: `events::tick(&mut app)`
зовуётся каждый кадр главного цикла и вызывает `on_tick` у всех элементов,
включая скрытые. Паника в колбэке не оставляет терминал сломанным
(`vexel::install_panic_hook` в main).
