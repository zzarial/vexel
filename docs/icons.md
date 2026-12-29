# Работа с иконками и шрифтами

Каждая иконка получает имя и отдельный код Unicode в приватном диапазоне. Положите SVG рядом с `icons.toml`. В секции `[pack]` задайте идентификатор и имя семейства шрифта, а для каждой иконки укажите код и путь к SVG. [Пример манифеста](../examples/icon_pack/icons.toml).

Соберите набор из корня репозитория. Обычные SVG-наборы используют FontForge. Набор демо с рамками модалок использует FontTools. Для обоих способов нужны Python 3.11+ и Fontconfig.

```sh
uv run --with fonttools python tools/vexel_icons.py build examples/icon_pack/icons.toml --out target/demo-icons
```

В каталоге результата появятся `font.ttf`, описание набора `pack.json` и модуль Rust `catalog.rs`. Скопируйте модуль в `src/catalog.rs` своего приложения. Для получения символа по имени используйте каталог.

Глифы рамки модалки U+E112–U+E119 рассчитаны на JetBrains Mono и клетку 10×22 пикселя. При других метриках толщина и стыки могут отличаться. При недоступном наборе рендерер использует обычные Unicode-глифы.

Глифы U+E11A–U+E11E доступны в каталоге для пользовательских элементов. Встроенные уведомления и схемы GenUI используют стандартные символы терминала. Математические графики строятся из символов Брайля.

```rust
mod catalog;

fn folder_label() -> Result<String, vexel::icons::UnknownIcon> {
    let icon = catalog::ICONS.resolve("folder")?;
    Ok(format!("{icon} Открыть").trim_start().to_owned())
}
```

В foot установите собранный шрифт в пользовательский каталог шрифтов. Приложение при обычном запуске проверяет через Fontconfig, содержит ли указанное семейство нужный символ.

```sh
install -Dm644 target/demo-icons/font.ttf ~/.local/share/fonts/vexel-demo.ttf
fc-cache ~/.local/share/fonts
cargo run --example test
```

Для Kitty инструмент может открыть отдельное окно с нужным шрифтом и запустить в нём приложение.

```sh
python3 tools/vexel_icons.py run --pack target/demo-icons -- cargo run --example test
```

Если набор недоступен, известное имя возвращает пустую строку. Опечатка в имени возвращает ошибку `UnknownIcon`. [Генератор](../tools/vexel_icons.py) и [поиск символа](../src/icons.rs).
