// cargo run --example test
//
// Прокручиваемый экран с примерами базовых элементов Vexel.
// Правила при пополнении:
// 1. у каждого элемента уникальный id — ищем по id, а не по индексу,
//    поэтому блоки можно переставлять местами
// 2. Старые секции закреплены внутри панели, новые карточки идут сеткой ниже.
// 3. новый блок = отдельная build_* функция + комментарий, что именно проверяем
// 4. элемент кладётся туда, где стоит app.cursor: перед вложением ставим cursor на родителя

use std::cell::{Cell, RefCell};
use std::io;

use vexel::events::close_overlay;
use vexel_genui::Registry;
use vexel::{
    clone_element, Align, AppState, Border, CaretMode, Color, Element, ElementCode, ElementData,
    Event, FocusMode, InputExpansion, NamedColor, Position, Rgb, Style, TextStyle,
};

#[path = "icon_pack/catalog.rs"]
mod icon_catalog;
#[path = "test/styles.rs"]
mod styles;

#[path = "test/gen_widgets.rs"]
mod gen_widgets;
#[path = "test/markdown.rs"]
mod markdown;

use styles::button_style;

// ───────────── хелперы для работы с состоянием ─────────────

// верхняя строка: последнее событие. по ней видно, что события доходят
fn set_status(app: &mut AppState, text: &str) {
    app.set_text("status", &format!("event: {text}"));
}

// хелпер: навешивает on_focus и on_unfocus на контейнер — при наведении бордер подсвечивается, при уходе возвращает серый.
// код ДОПОЛНЯЕТСЯ, а не заменяется: у элемента могут уже быть колбэки
// (on_tick debug-бокса) — замена целиком их стирала
fn set_box_focus(app: &mut AppState, box_id: &'static str, highlight: Color) {
    let Some(index) = app.find_id(box_id) else { return };
    let el = &mut app.elements[index];
    let mut code = el.code.take().unwrap_or_default();
    code.on_focus = Some(Box::new(move |app: &mut AppState, _idx| {
        let Some(i) = app.find_id(box_id) else { return false };
        if let Some(ref mut border) = app.elements[i].style.border {
            border.color = highlight;
            true
        } else {
            false
        }
    }));
    code.on_unfocus = Some(Box::new(move |app: &mut AppState, _idx| {
        let Some(i) = app.find_id(box_id) else { return false };
        if let Some(ref mut border) = app.elements[i].style.border {
            border.color = Color::Named(NamedColor::BrightBlack);
            true
        } else {
            false
        }
    }));
    el.code = Some(code);
}

// ───────────── блоки экрана ─────────────

// Заголовок и статус идут перед секциями.
fn build_title(app: &mut AppState) {
    app.push_child(Element::text(
        "title",
        "vexel test",
        Style {
            x: 1,
            width: Some(118),
            height: Some(1),
            color: Color::Named(NamedColor::BrightWhite),
            text_style: TextStyle::Bold,
            ..Default::default()
        },
    ));
}

fn build_status(app: &mut AppState) {
    // push_child опускает cursor на новый элемент — чтобы следующая секция
    // была соседом root, а не ребёнком title, возвращаем cursor на root
    app.cursor = 0;
    app.push_child(Element::text(
        "status",
        "event: -",
        Style {
            x: 1,
            width: Some(118),
            height: Some(1),
            color: Color::Named(NamedColor::BrightBlack),
            ..Default::default()
        },
    ));
}

// Координаты старых секций отсчитываются от панели под статусом.

fn build_colors(app: &mut AppState, parent: usize) {
    // контейнер с рамкой + все 16 NamedColor одной колонкой
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_colors", Style {
        x: 1,
        y: 1,
        width: Some(22),
        height: Some(19),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    // cursor на контейнер -> push_child кладёт текст внутрь него.
    // дети стекаются сами: title, потом 16 цветов подряд (margin 0, плотный список)
    app.cursor = app.find_id("box_colors").expect("box_colors");
    let mut title = Element::text("colors_title", "NamedColor", Style {
        x: 1,
        width: Some(15),
        height: Some(1),
        color: Color::Named(NamedColor::BrightWhite),
        ..Default::default()
    });
    title.class = "named_colors".into();
    app.push_child(title);

    let colors = [
        ("color_black", "Black", NamedColor::Black),
        ("color_red", "Red", NamedColor::Red),
        ("color_green", "Green", NamedColor::Green),
        ("color_yellow", "Yellow", NamedColor::Yellow),
        ("color_blue", "Blue", NamedColor::Blue),
        ("color_magenta", "Magenta", NamedColor::Magenta),
        ("color_cyan", "Cyan", NamedColor::Cyan),
        ("color_white", "White", NamedColor::White),
        ("color_bright_black", "BrightBlack", NamedColor::BrightBlack),
        ("color_bright_red", "BrightRed", NamedColor::BrightRed),
        ("color_bright_green", "BrightGreen", NamedColor::BrightGreen),
        ("color_bright_yellow", "BrightYellow", NamedColor::BrightYellow),
        ("color_bright_blue", "BrightBlue", NamedColor::BrightBlue),
        ("color_bright_magenta", "BrightMagenta", NamedColor::BrightMagenta),
        ("color_bright_cyan", "BrightCyan", NamedColor::BrightCyan),
        ("color_bright_white", "BrightWhite", NamedColor::BrightWhite),
    ];
    for (id, label, color) in colors {
        app.cursor = app.find_id("box_colors").expect("box_colors");
        let mut row = Element::text(id, label, Style {
            x: 1,
            width: Some(15),
            height: Some(1),
            color: Color::Named(color),
            ..Default::default()
        });
        row.class = "named_colors".into();
        app.push_child(row);
    }
}

fn build_rgb(app: &mut AppState, parent: usize) {
    // truecolor: цвет символов и заливка через Rgb
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_rgb", Style {
        x: 24,
        y: 1,
        width: Some(30),
        height: Some(10),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    let foreground = [
        ("rgb_red", "Rgb(255,80,80)", Rgb { r: 255, g: 80, b: 80 }),
        ("rgb_green", "Rgb(80,255,80)", Rgb { r: 80, g: 255, b: 80 }),
        ("rgb_blue", "Rgb(80,80,255)", Rgb { r: 80, g: 80, b: 255 }),
        ("rgb_yellow", "Rgb(255,255,80)", Rgb { r: 255, g: 255, b: 80 }),
    ];
    for (id, label, rgb) in foreground {
        app.cursor = app.find_id("box_rgb").expect("box_rgb");
        app.push_child(Element::text(id, label, Style {
            x: 1,
            width: Some(28),
            height: Some(1),
            color: Color::Rgb(rgb),
            ..Default::default()
        }));
    }

    let backgrounds = [
        ("rgb_bg_1", "background Rgb(60,60,70)", Rgb { r: 60, g: 60, b: 70 }),
        ("rgb_bg_2", "background Rgb(120,0,120)", Rgb { r: 120, g: 0, b: 120 }),
        ("rgb_bg_3", "background Rgb(0,90,90)", Rgb { r: 0, g: 90, b: 90 }),
    ];
    for (id, label, rgb) in backgrounds {
        app.cursor = app.find_id("box_rgb").expect("box_rgb");
        app.push_child(Element::text(id, label, Style {
            x: 1,
            width: Some(28),
            height: Some(1),
            background: Some(Color::Rgb(rgb)),
            ..Default::default()
        }));
    }

    // цвет + фон одновременно
    app.cursor = app.find_id("box_rgb").expect("box_rgb");
    app.push_child(Element::text("rgb_both", "white on Rgb(120,0,60)", Style {
        x: 1,
        width: Some(28),
        height: Some(1),
        color: Color::Named(NamedColor::BrightWhite),
        background: Some(Color::Rgb(Rgb { r: 120, g: 0, b: 60 })),
        ..Default::default()
    }));
}

fn build_text_styles(app: &mut AppState, parent: usize) {
    // все 8 комбинаций TextStyle (3 флага = 2^3)
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_styles", Style {
        x: 1,
        y: 20,
        width: Some(22),
        height: Some(10),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    let styles = [
        ("style_normal", "Normal", TextStyle::Normal),
        ("style_bold", "Bold", TextStyle::Bold),
        ("style_italic", "Italic", TextStyle::Italic),
        ("style_underline", "Underline", TextStyle::Underline),
        ("style_bold_italic", "BoldItalic", TextStyle::BoldItalic),
        ("style_bold_underline", "BoldUnderline", TextStyle::BoldUnderline),
        ("style_italic_underline", "ItalicUnderline", TextStyle::ItalicUnderline),
        ("style_all", "BoldItalicUnderline", TextStyle::BoldItalicUnderline),
    ];
    for (id, label, text_style) in styles {
        app.cursor = app.find_id("box_styles").expect("box_styles");
        let mut row = Element::text(id, label, Style {
            x: 1,
            width: Some(20),
            height: Some(1),
            text_style,
            ..Default::default()
        });
        row.class = "text_styles".into();
        app.push_child(row);
    }
}

fn build_controls(app: &mut AppState, parent: usize, folder: &str) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_controls", Style {
        x: 24,
        y: 11,
        width: Some(30),
        height: Some(20), // 6 кнопок по 3 строки + рамка
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    // Модалка: создаётся при первом открытии, дальше только show/hide
    let label = format!("{folder} open modal");
    let mut open = Element::button("open_modal", label.trim_start(), button_style(1, 26));
    open.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            open_modal(app);
            true
        })),
        ..Default::default()
    });
    app.push_child(open);

    // 1. кнопка-счётчик: on_click меняет свой же label.
    // Cell нужен потому что Fn не даёт менять захваченные переменные
    let clicks = Cell::new(0u32);
    let mut counter = Element::button("counter", "count: 0", button_style(1, 26));
    counter.code = Some(ElementCode {
        on_click: Some(Box::new(move |_, app: &mut AppState| {
            let n = clicks.get() + 1;
            clicks.set(n);
            let Some(index) = app.find_id("counter") else { return false};
            if let ElementData::ButtonData { label } = &mut app.elements[index].data {
                *label = format!("count: {n}");
                true
            } else {
                false
            }
        })),
        ..Default::default()
    });
    app.cursor = app.find_id("box_controls").expect("box_controls");
    app.push_child(counter);

    // остальные кнопки кладутся через push_sibling:
    // cursor сам уезжает на предыдущего родителя, sibling попадает туда же.
    // в потоке каждая следующая кнопка встаёт под предыдущей
    let mut toggle = Element::button("toggle", "toggle red", button_style(1, 26));
    toggle.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            let Some(index) = app.find_id("red_target") else { return false };
            if app.elements[index].style.visible {
                app.set_subtree_visible(index, false);
                set_status(app, "hidden: red_target");
                true
            } else {
                app.set_subtree_visible(index, true);
                set_status(app, "shown: red_target");
                false
            }
        })),
        ..Default::default()
    });
    app.push_sibling(toggle);

    // 2. delete_element: скрывает цель навсегда (вернуть может только toggle)
    let mut remove = Element::button("remove", "remove red", button_style(1, 26));
    remove.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            let Some(index) = app.find_id("red_target") else { return false };
            app.set_subtree_visible(index, false);
            set_status(app, "delete_element: red_target");
            true
        })),
        ..Default::default()
    });
    app.push_sibling(remove);

    // 3. hit_test + координаты клика из Event::Click
    let mut log_click = Element::button("log_click", "log click", button_style(1, 26));
    log_click.code = Some(ElementCode {
        on_click: Some(Box::new(|event, app: &mut AppState| {
            if let Event::Click { x, y } = event {
                set_status(app, &format!("click x={x} y={y}"));
                true
            } else {
                false
            }
        })),
        ..Default::default()
    });
    app.push_sibling(log_click);

    // 4. каскад: кнопка ловит клавиши БЕЗ фокуса — она первая съевшая в регионе.
    // жадничать нельзя: голые буквы (например 'm') должны доехать до root,
    // поэтому всё, что не наша навигация, отдаём честным false
    let mut arrows = Element::button("arrows", "up/down", button_style(1, 26));
    arrows.code = Some(ElementCode {
        on_key: Some(Box::new(|event, app: &mut AppState| {
            let text = match event {
                Event::Up => "on_key: Up",
                Event::Down => "on_key: Down",
                Event::Tab => "on_key: Tab",
                Event::Enter => "on_key: Enter",
                Event::Backspace => "on_key: Backspace",
                // Esc и Click сюда не доходят: Esc ловит main, Click идёт в on_click
                _ => return false,
            };
            let Some(index) = app.find_id("arrows") else { return false };
            if let ElementData::ButtonData { label } = &mut app.elements[index].data {
                *label = text.to_string();
            }
            set_status(app, text);
            true
        })),
        ..Default::default()
    });
    app.push_sibling(arrows);
}

const MODAL_ITEMS: [&str; 8] = [
    "list 1", "list 2", "list 3", "list 4", "list 5", "list 6", "list 7", "list 8",
];

fn open_modal(app: &mut AppState) {
    if app.overlay.is_some() {
        return;
    }

    // уже создавали раньше? тогда просто показать (элементы не удаляются из вектора)
    if let Some(index) = app.find_id("modal") {
        app.set_subtree_visible(index, true);
        app.open_general(index); // пара (general, focused) в стек; focused = первый focusable = поиск
        app.overlay = Some(index);// блокирующая модалка: клик мимо замалчивается (OverlayMode)
        set_status(app, "modal: shown");
        return;
    }

    // absolute = координаты от угла экрана.
    // hit_test идёт с конца rects -> модалка, нарисованная последней, кликается первой
    app.cursor = 0;
    // align: Center — модалка стоит по центру экрана и сама перецентрируется
    // при ресайзе (layout пересчитывается, ресайз поднимает dirty)
    // тёмная панель со скруглённой рамкой; ПОРЯДОК ДЕТЕЙ = ПРИОРИТЕТ ЦЕПОЧКИ,
    // дубликатов принимаемых событий нет: поиск ест печать, список ест стрелки и Enter
    app.push_child(Element::container_rounded("modal", Style {
        width: Some(46),
        height: Some(15),
        position: Position::Absolute,
        align: Align::Center,
        background: Some(Color::Rgb(Rgb { r: 30, g: 30, b: 45 })),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightMagenta) }),
        ..Default::default()
    }));

    // строка поиска: полоса-фон на всю ширину. padding НЕ даём: при высоте 1
    // inset съедает всю внутреннюю высоту и draw_input молча выходит
    let mut search = Element::input("modal_search", "search items", InputExpansion::Right, Style {
        x: 1,
        width: Some(42),
        height: Some(1),
        background: Some(Color::Rgb(Rgb { r: 44, g: 48, b: 64 })),
        ..Default::default()
    });
    if let Some(code) = search.code.as_mut() {
        if let Some(on_key) = code.on_key.take() {
            code.on_key = Some(Box::new(move |event, app| {
                !matches!(event, Event::Up | Event::Down) && on_key(event, app)
            }));
        }
        // on_change: значение поиска изменилось -> пересобрать список фильтром.
        // имя регистр не важно: обе стороны в lowercase
        code.on_change = Some(Box::new(|app: &mut AppState, query: String| {
            let q = query.to_lowercase();
            let filtered: Vec<&str> = MODAL_ITEMS.iter()
                .filter(|name| name.to_lowercase().contains(&q))
                .copied()
                .collect();
            let Some(index) = app.find_id("modal_list") else { return false };
            let mut el = clone_element(&app.elements[index]);
            el.data.list_replace(&filtered);
            app.update_element(el);
            false // это уведомление, не потребление события
        }));
    }
    app.push_child(search);

    // список из библиотеки: Element::list вшивает навигацию (Up/Down — данные
    // списка, каретку не трогают). приложение решает только «что значит выбрал».
    // push_child опускает cursor на search — курсор возвращаем на модалку,
    // иначе список станет ребёнком поисковой строки и получит h=0
    app.cursor = app.find_id("modal").expect("modal");
    let mut list = Element::list("modal_list", &MODAL_ITEMS, Style {
        x: 0,
        margin: 1,
        width: Some(44),
        height: Some(MODAL_ITEMS.len() as u16),
        background: Some(Color::Rgb(Rgb { r: 30, g: 30, b: 45 })),
        ..Default::default()
    });
    if let Some(code) = list.code.as_mut() {
        // Enter в списке дёргает on_select — здесь: статус + закрыть модалку.
        // имя берём из самого списка: после фильтрации индексы съехали
        code.on_select = Some(Box::new(|app: &mut AppState, item| {
            let Some(name) = app.find_id("modal_list")
                .and_then(|i| app.elements.get(i))
                .and_then(|el| el.data.list_item(item))
            else { return true };
            let status = format!("selected: {name}");
            close_modal(app);
            set_status(app, &status);
            true
        }));
    }
    app.push_child(list);

    // футер с хинтами: фон = фон панели, иначе ячейки текста зальются
    // цветом темы и полоса будет чужой на тёмной модалке
    app.cursor = app.find_id("modal").expect("modal");
    app.push_child(Element::text("modal_footer", "esc: закрыть    клик / enter: выбрать", Style {
        x: 1,
        margin: 1,
        width: Some(42),
        height: Some(1),
        color: Color::Named(NamedColor::BrightBlack),
        background: Some(Color::Rgb(Rgb { r: 30, g: 30, b: 45 })),
        ..Default::default()
    }));

    // таймер: on_tick зовётся каждый кадр главного цикла (tick в main).
    // ~5 секунд при 60 кадрах/сек, потом модалка закрывается сама
    let elapsed = Cell::new(0u32);
    let modal_index = app.find_id("modal").unwrap_or(0);
    if let Some(slot) = app.elements.get_mut(modal_index) {
        slot.code = Some(ElementCode {
            on_tick: Some(Box::new(move |app: &mut AppState, _idx| {
                let Some(i) = app.find_id("modal") else { return false };
                if !app.elements[i].style.visible {
                    elapsed.set(0);// модалку закрыли — таймер пойдёт с нуля в следующий раз
                    return false;
                }
                let n = elapsed.get() + 1;
                elapsed.set(n);
                false // таймер не потребляет событий ввода
            })),
            ..Default::default()
        });
    }

    // блокирующая модалка: клик мимо замалчивается, Esc закрывает (dispatch знает app.overlay)
    app.overlay = Some(modal_index);
    app.open_general(modal_index);
    set_status(app, "modal: created");
}

fn close_modal(app: &mut AppState) {
    close_overlay(app);
    set_status(app, "modal: closed");
}

fn build_inputs(app: &mut AppState, parent: usize) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_inputs", Style {
        x: 55,
        y: 1,
        width: Some(30),
        height: Some(18),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    // 4 инпута = 4 режима InputExpansion + caret_mode + focus_mode:
    // down   = Down,      caret Hidden,  focus Move  (фокус по НАВЕДЕНИЮ)
    // right  = Right,     caret OnFocus, focus Move  (фокус по НАВЕДЕНИЮ)
    // both   = RightDown, caret OnFocus, focus Click
    // none   = None,      caret OnFocus, focus Click
    // margin 1 — щель между соседями в потоке. Редактирование СИСТЕМНОЕ:
    // дефолтный on_key инпута (из Element::input) печатает/стирает в каретку,
    // колбэк не нужен. Инпут растёт в layout: нижние соседи уезжают вниз вместе с ним
    app.cursor = app.find_id("box_inputs").expect("box_inputs");
    let mut input_down = Element::input("input_down", "direction: down", InputExpansion::Down, Style {
        x: 1,
        margin: 1,
        width: Some(18),
        height: Some(3),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlue) }),
        ..Default::default()
    });
    if let ElementData::InputData { caret_mode, max_width, max_height, .. } = &mut input_down.data {
        *caret_mode = CaretMode::Hidden;
        *max_width = 26;
        *max_height = 4;
    }
    input_down.focus_mode = FocusMode::Move; // hover фокусирует
    app.push_child(input_down);

    app.cursor = app.find_id("box_inputs").expect("box_inputs");
    let mut input_right = Element::input("input_right", "direction: right", InputExpansion::Right, Style {
        x: 1,
        margin: 1,
        width: Some(18),
        height: Some(3),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlue) }),
        ..Default::default()
    });
    if let ElementData::InputData { caret_mode, max_width, max_height, .. } = &mut input_right.data {
        *caret_mode = CaretMode::OnFocus;
        *max_width = 26;
        *max_height = 6;
    }
    input_right.focus_mode = FocusMode::Move; // hover фокусирует
    app.push_child(input_right);

    app.cursor = app.find_id("box_inputs").expect("box_inputs");
    let mut input_both = Element::input("input_both", "", InputExpansion::RightDown, Style {
        x: 1,
        margin: 1,
        width: Some(25),
        height: Some(3),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlue) }),
        ..Default::default()
    });
    if let ElementData::InputData { caret_mode, max_width, max_height, .. } = &mut input_both.data {
        *caret_mode = CaretMode::OnFocus;
        *max_width = 26;
        *max_height = 4;
    }
    input_both.focus_mode = FocusMode::Click; // click
    app.push_child(input_both);

    app.cursor = app.find_id("box_inputs").expect("box_inputs");
    let mut input_none = Element::input("input_none", "direction: none", InputExpansion::None, Style {
        x: 1,
        margin: 1,
        width: Some(17),
        height: Some(3),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlue) }),
        ..Default::default()
    });
    if let ElementData::InputData { caret_mode, .. } = &mut input_none.data {
        *caret_mode = CaretMode::OnFocus;
    }
    input_none.focus_mode = FocusMode::Click; // click
    app.push_child(input_none);
}

fn build_misc(app: &mut AppState, parent: usize) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_misc", Style {
        x: 55,
        y: 19,
        width: Some(30),
        height: Some(7),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    // 1. border у текста: draw_text рисует рамку вокруг строки. margin 1 —
    // отодвинут от верхней рамки бокса
    app.cursor = app.find_id("box_misc").expect("box_misc");
    app.push_child(Element::text("text_border", "text + border", Style {
        x: 1,
        margin: 1,
        width: Some(20),
        height: Some(3),
        border: Some(Border { width: 1, color: Color::Named(NamedColor::Magenta) }),
        ..Default::default()
    }));

    // 2. красная цель для кнопок toggle / remove
    app.cursor = app.find_id("box_misc").expect("box_misc");
    app.push_child(Element::text(
        "red_target",
        "RED TARGET (toggle / remove)",
        Style {
            x: 1,
            width: Some(28),
            height: Some(3),
            color: Color::Named(NamedColor::BrightWhite),
            background: Some(Color::Named(NamedColor::Red)),
            ..Default::default()
        },
    ));
}

// ───────────── темы ─────────────

// кастомная тема: палитра перекрывает значения NamedColor,
// placeholder приглушается формулой (mix с белым)
fn theme_custom() -> vexel::Theme {
    use std::collections::HashMap;
    let mut palette = HashMap::new();
    palette.insert(NamedColor::Red, Color::Rgb(Rgb { r: 255, g: 60, b: 60 }));
    palette.insert(NamedColor::BrightCyan, Color::Rgb(Rgb { r: 255, g: 170, b: 85 }));
    palette.insert(NamedColor::BrightBlack, Color::Rgb(Rgb { r: 144, g: 153, b: 184 }));
    palette.insert(NamedColor::White, Color::Rgb(Rgb { r: 240, g: 240, b: 240 }));
    palette.insert(NamedColor::BrightWhite, Color::Rgb(Rgb { r: 255, g: 255, b: 255 }));
    vexel::Theme {
        background: Color::Rgb(Rgb { r: 18, g: 20, b: 28 }),
        palette,
        ..Default::default()
    }
}

// блок-свитч тем: кнопки, каждая ставит свою тему в app.theme
fn build_themes(app: &mut AppState, parent: usize) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_themes", Style {
        x: 86,
        y: 1,
        width: Some(34),
        height: Some(12),
        position: Position::Local,
        // стартовый цвет = цвет покоя (BrightBlack), как у всех боксов:
        // жёлтый здесь выглядит как залипший hover-эффект
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    app.cursor = app.find_id("box_themes").expect("box_themes");
    app.push_child(Element::text(
        "themes_title",
        "темы: дефолт / кастом / светлая",
        Style { x: 1, width: Some(32), height: Some(1), ..Default::default() },
    ));

    // после title курсор стоит на title — возвращаем на контейнер,
    // иначе кнопка станет ребёнком текста и сожмётся по его высоте
    app.cursor = app.find_id("box_themes").expect("box_themes");
    let mut theme_default = Element::button("theme_default", "default", button_style(1, 32));
    theme_default.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            app.theme = vexel::Theme::default();
            set_status(app, "theme: default");
            true
        })),
        ..Default::default()
    });
    app.push_child(theme_default);

    let mut theme_custom_btn = Element::button("theme_custom", "custom", button_style(1, 32));
    theme_custom_btn.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            app.theme = theme_custom();
            set_status(app, "theme: custom");
            true
        })),
        ..Default::default()
    });
    app.push_sibling(theme_custom_btn);

    let mut theme_light = Element::button("theme_light", "light", button_style(1, 32));
    theme_light.code = Some(ElementCode {
        on_click: Some(Box::new(|_, app: &mut AppState| {
            app.theme = vexel::Theme {
                background: Color::Rgb(Rgb { r: 235, g: 235, b: 230 }),
                palette: [
                    (NamedColor::White, Color::BLACK),
                    (NamedColor::BrightCyan, Color::Rgb(Rgb { r: 0, g: 86, b: 105 })),
                    (NamedColor::BrightBlack, Color::Rgb(Rgb { r: 75, g: 82, b: 95 })),
                ].into(),
                ..Default::default()
            };
            set_status(app, "theme: light");
            true
        })),
        ..Default::default()
    });
    app.push_sibling(theme_light);
}

fn build_scroll(app: &mut AppState, parent: usize) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_scroll", Style {
        x: 86,
        y: 13,
        width: Some(34),
        height: Some(10),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));
    app.push_child(Element::label("scroll_title", "Текст · колесо мыши", Style {
        x: 1,
        height: Some(1),
        color: Color::Named(NamedColor::BrightBlack),
        ..Default::default()
    }));
    app.push_sibling(Element::container("scroll_content", Style {
        height: Some(7),
        ..Default::default()
    }));
    let content = app.cursor;
    app.set_scrollable(content, true);
    app.set_class_style("scroll_text", styles::scroll_text_style());

    let paragraphs = [
        concat!(
            "Утром мы вышли из посёлка и пошли вдоль реки. ",
            "После ночного дождя тропа размокла, и на свежей глине виднелись следы косули.",
        ),
        concat!(
            "У старого моста мы остановились сверить карту. За мостом начинался крутой подъём, ",
            "а дальше лес редел и становилось видно озеро. На берегу стояла пустая лодка, ",
            "привязанная к низкой берёзе.",
        ),
        concat!(
            "Мы пообедали у воды и вернулись через сосновый лес. ",
            "К вечеру ветер разогнал облака, и на мокрой дороге отражались фонари посёлка.",
        ),
    ];
    for (index, paragraph) in paragraphs.into_iter().enumerate() {
        let mut text = Element::text(&format!("scroll_text_{index}"), paragraph, Style::default());
        text.class = "scroll_text".into();
        app.cursor = content;
        app.push_child(text);
    }
}

fn build_widget_gallery(app: &mut AppState) {
    let mut registry = Registry::new();
    registry.on_event(gen_widgets::update_dashboard);
    for (id, title, columns, programs) in [
        (
            "gen_widgets",
            "Виджеты",
            4,
            &[
                gen_widgets::OVERVIEW,
                gen_widgets::TODO,
                gen_widgets::HELP,
                gen_widgets::NOTICES,
                gen_widgets::QUIZ,
                gen_widgets::PANELS,
            ][..],
        ),
        (
            "gen_dashboard",
            "Интерактивные графики",
            4,
            &[gen_widgets::DASHBOARD][..],
        ),
        (
            "gen_charts",
            "Статические графики",
            3,
            &[gen_widgets::CHARTS][..],
        ),
        (
            "gen_diagrams",
            "Схемы и расписание",
            3,
            &[gen_widgets::DIAGRAMS][..],
        ),
    ] {
        app.cursor = 0;
        let header_id = if id == "gen_widgets" {
            "gen_widgets_hint".into()
        } else {
            format!("{id}.title")
        };
        app.push_child(Element::label(
            &header_id,
            title,
            Style {
                x: 1,
                margin: 1,
                height: Some(1),
                color: Color::Named(NamedColor::Text),
                text_style: TextStyle::Bold,
                ..Default::default()
            },
        ));
        app.push_sibling(Element::grid(id, columns, 28, Style::default()));
        let parent = app.cursor;
        for program in programs {
            mount_gallery_widget(&registry, app, parent, program);
        }
    }
    for (id, value) in [("cycles", "3"), ("interest", "10")] {
        gen_widgets::update_dashboard(
            app,
            vexel_genui::GenEvent {
                id: id.into(),
                action: "change".into(),
                value: Some(value.into()),
            },
        );
    }
}

fn mount_gallery_widget(registry: &Registry, app: &mut AppState, parent: usize, program: &str) {
    if let Err(errors) = registry.mount(app, parent, program) {
        let error = &errors[0];
        app.set_text(
            "gen_widgets_hint",
            &format!("Строка {} — {}", error.line, error.message),
        );
    }
}

// debug-бокс: живой снимок AppState. подписи статичные, значения обновляются
// из on_tick контейнера — и только когда строка-сводка реально изменилась,
// иначе каждый кадр помечал бы экран dirty без нужды
fn build_debug(app: &mut AppState, parent: usize) {
    app.cursor = parent;
    app.push_child(Element::container_rounded("box_debug", Style {
        x: 86,
        y: 23,
        width: Some(34),
        height: Some(13),
        position: Position::Local,
        border: Some(Border { width: 1, color: Color::Named(NamedColor::BrightBlack) }),
        ..Default::default()
    }));

    app.cursor = app.find_id("box_debug").expect("box_debug");
    app.push_child(Element::label("debug_title", "debug", Style {
        x: 1,
        width: Some(10),
        height: Some(1),
        color: Color::Named(NamedColor::BrightWhite),
        text_style: TextStyle::Bold,
        ..Default::default()
    }));

    // Координаты подписей и значений внутри рамки.
    let rows = [
        ("focused", 27),
        ("cursor",  28),
        ("general", 29),
        ("overlay", 30),
        ("dirty",   31),
        ("elems",   32),
        ("sel",     33),
        ("stack",   34),
        ("query",   35),
        ("list",    36),
    ];
    for (name, y) in rows {
        app.cursor = app.find_id("box_debug").expect("box_debug");
        app.push_child(Element::label(&format!("dbg_l_{name}"), name, Style {
            y: y - 26,
            width: Some(8),
            height: Some(1),
            position: Position::Local,
            color: Color::Named(NamedColor::BrightBlack),
            ..Default::default()
        }));
        app.cursor = app.find_id("box_debug").expect("box_debug");
        app.push_child(Element::text(&format!("dbg_v_{name}"), "-", Style {
            x: 10,
            y: y - 26,
            width: Some(21),
            height: Some(1),
            position: Position::Local,
            color: Color::Named(NamedColor::BrightWhite),
            ..Default::default()
        }));
    }

    // on_tick контейнера: собрать сводку, сравнить с прошлой, обновить значения.
    // String не Copy, поэтому Cell не годится — RefCell: borrow() даёт читаемый доступ
    let last = RefCell::new(String::new());
    let Some(slot) = app.find_id("box_debug").and_then(|i| app.elements.get_mut(i)) else { return };
    slot.code = Some(ElementCode {
        on_tick: Some(Box::new(move |app: &mut AppState, _idx| {
            let summary = debug_summary(app);
            if last.borrow().as_str() == summary { return false; } // без изменений — экран не трогаем
            *last.borrow_mut() = summary.clone();
            update_debug(app, &summary);
            false // тик не потребляет событий ввода
        })),
        ..Default::default()
    });
}

// id элемента по индексу (или "-" для пустых слотов) — для снимка состояния
fn id_or_dash(app: &AppState, index: usize) -> String {
    app.elements.get(index).map_or("-".to_string(), |el| el.id.to_string())
}

// сводка состояния одной строкой: 10 полей через '|', удобна и для сравнения, и для разбора
fn debug_summary(app: &AppState) -> String {
    let overlay = app.overlay.map_or("-".to_string(), |i| id_or_dash(app, i));
    let sel = match (app.anchor, app.head) {
        (Some((_, a)), Some((_, b))) => format!("{a}..{b}"),
        _ => "-".to_string(),
    };
    // query: что видит фильтр; list: позиция выделения в отфильтрованном списке
    let query = app.find_id("modal_search")
        .and_then(|i| app.elements.get(i))
        .and_then(|el| match &el.data {
            ElementData::InputData { value, .. } => Some(value.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "-".to_string());
    let list = app.find_id("modal_list")
        .and_then(|i| app.elements.get(i))
        .and_then(|el| match &el.data {
            ElementData::ListData { items, selected } => {
                Some(format!("{}/{}", if items.is_empty() { 0 } else { selected + 1 }, items.len()))
            }
            _ => None,
        })
        .unwrap_or_else(|| "-".to_string());
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        id_or_dash(app, app.focused),
        id_or_dash(app, app.cursor),
        id_or_dash(app, app.general_focused),
        overlay,
        app.dirty,
        app.elements.len(),
        sel,
        app.focus_stack.len(),
        query,
        list,
    )
}

// разложить сводку по value-элементам. clone -> правка -> update_element,
fn update_debug(app: &mut AppState, summary: &str) {
    let ids = [
        "dbg_v_focused", "dbg_v_cursor", "dbg_v_general", "dbg_v_overlay",
        "dbg_v_dirty", "dbg_v_elems", "dbg_v_sel", "dbg_v_stack",
        "dbg_v_query", "dbg_v_list",
    ];
    let mut parts = summary.split('|');
    for id in ids {
        let Some(val) = parts.next() else { break };
        let Some(index) = app.find_id(id) else { continue };
        let mut el = clone_element(&app.elements[index]);
        el.data = ElementData::TextData(val.to_string());
        if id == "dbg_v_dirty" {
            // dirty=true подсвечиваем: видно, что кадр сейчас перерисуется
            el.style.color = if val == "true" {
                Color::Named(NamedColor::BrightYellow)
            } else {
                Color::Named(NamedColor::BrightWhite)
            };
        }
        app.update_element(el);
    }
}

// ───────────── main ─────────────

fn main() -> io::Result<()> {
    let mut app = AppState::new();
    app.elements[0].code = Some(ElementCode {
        on_key: Some(Box::new(|event, app| {
            if event == Event::Escape && app.overlay.is_some() {
                close_modal(app);
                true
            } else {
                false
            }
        })),
        ..Default::default()
    });

    app.set_scrollable(0, true);
    build_title(&mut app);
    build_status(&mut app);
    app.cursor = 0;
    // Заголовок и статус занимают две строки. Панель заканчивается на строке 38.
    app.push_child(Element::container("dashboard", Style { height: Some(36), ..Default::default() }));
    let dashboard = app.cursor;

    build_colors(&mut app, dashboard);
    build_rgb(&mut app, dashboard);
    build_text_styles(&mut app, dashboard);
    let folder = icon_catalog::ICONS.resolve("folder").map_err(io::Error::other)?;
    build_controls(&mut app, dashboard, folder);
    build_inputs(&mut app, dashboard);
    build_misc(&mut app, dashboard);
    build_themes(&mut app, dashboard);
    build_debug(&mut app, dashboard);
    build_scroll(&mut app, dashboard);
    markdown::build(&mut app);
    build_widget_gallery(&mut app);

    // hover-эффект боксов: рамка подсвечивается при наведении (on_focus),
    // гаснет при уходе (on_unfocus). боксы mode 2 — hover двигает фокус
    set_box_focus(&mut app, "box_colors",   Color::Named(NamedColor::Cyan));
    set_box_focus(&mut app, "box_rgb",      Color::Named(NamedColor::Yellow));
    set_box_focus(&mut app, "box_styles",   Color::Named(NamedColor::White));
    set_box_focus(&mut app, "box_controls", Color::Named(NamedColor::BrightGreen));
    set_box_focus(&mut app, "box_inputs",   Color::Named(NamedColor::BrightBlue));
    set_box_focus(&mut app, "box_misc",     Color::Named(NamedColor::BrightMagenta));
    set_box_focus(&mut app, "box_themes",   Color::Named(NamedColor::BrightYellow));
    set_box_focus(&mut app, "box_debug",    Color::Named(NamedColor::BrightCyan));
    set_box_focus(&mut app, "box_scroll",   Color::Named(NamedColor::BrightCyan));

    // фокус на инпуте: без фокуса символы уходят в root и никуда не печатаются
    app.focused = app.find_id("input_down").unwrap_or(0);

    app.run()
}
