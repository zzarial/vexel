# Работа с иконками и шрифтами

Каждая иконка получает имя и отдельный код Unicode в приватном диапазоне. Положите SVG рядом с `icons.toml`. В секции `[pack]` задайте идентификатор и имя семейства шрифта, а для каждой иконки укажите код и путь к SVG. [Пример манифеста](../examples/icon_pack/icons.toml).

Соберите набор из корня репозитория. Для сборки из SVG нужны Python 3.11+, FontForge и Fontconfig.

```sh
python3 tools/vexel_icons.py build examples/icon_pack/icons.toml --out target/demo-icons
```

В каталоге результата появятся `font.ttf`, описание набора `pack.json` и модуль Rust `catalog.rs`. Скопируйте модуль в `src/catalog.rs` своего приложения. Для получения символа по имени используйте каталог.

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
