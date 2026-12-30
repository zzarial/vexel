pub(super) const OVERVIEW: &str = r#"::vexel
card title="Слои Vexel"
pair label="Дерево" value="AppState"
pair label="Раскладка" value="Rect"
pair label="Оформление" value="Theme"
pair label="Кадр" value="Buffer"
divider
pair label="Вывод" value="Терминал" total=true
::end
"#;

pub(super) const QUIZ: &str = r#"::vexel
card title="Проверка знаний"
badge label="Vexel · События"
quiz question="Где хранится обработчик клика?" options="Theme|ElementCode|Buffer|Rect" correct=2 explanation="В ElementCode поле on_click задаёт реакцию на клик."
::end
"#;

pub(super) const TODO: &str = r#"::vexel
card title="Собрать экран Vexel"
todo items="Создать AppState|Добавить элементы|Настроить тему|Подключить действия|Запустить цикл" checked="1,2"
::end
"#;

pub(super) const NOTICES: &str = r#"::vexel
card title="Проверки Vexel"
notice kind=ok title="Сборка прошла" text="Примеры готовы к запуску."
notice kind=warn title="Узкий терминал" text="При сужении сетка переносит карточки."
notice kind=error title="Блок отклонён" text="В описании нет ::end."
::end"#;

pub(super) const HELP: &str = r#"::vexel
card title="Как это устроено"
faq mode=scroll questions="Что такое AppState?|Как работает diff?|Что задаёт Theme?" answers="В AppState хранится дерево элементов и состояние экрана.|Vexel сравнивает кадры и отправляет только изменения.|Тема задаёт фон, палитру и цвет выделения."
::end"#;

pub(super) const DASHBOARD: &str = r#"::vexel
card title="Частота процессора"
slider id=frequency label="Частота, МГц" min=40 max=240 value=240
progress id=relative_frequency value=240 max=240
stat id=relative_frequency_label title="Относительная частота" value="100.0%"

card title="Пропускная способность"
stat id=qspi_rate title="QSPI, 4 линии" value="20.0 МБ/с"
progress id=qspi_bar value=40 max=80
slider id=qspi label="Частота, МГц" min=1 max=80 value=40

::end"#;

pub(super) const CHARTS: &str = r#"::vexel
card title="Частота сигнала"
line id=signal points="0,0|1,0"
slider id=cycles label="Периодов" min=1 max=8 value=3

card title="Сложный процент"
stat id=balance title="Через семь лет" value="19 487 ₽"
line id=investment points="0,10000|7,19487"
slider id=interest label="Ставка, %" min=0 max=25 value=10

card title="График функции"
text variant=muted "f(x) = sin(x) + x/4"
function id=math_plot expr="sin(x) + x/4" xmin=-6 xmax=6 ymin=-3 ymax=3

card title="Гистограмма"
histogram id=columns values="1,3,6,10,14,12,8,4,1" yticks="0,4,8,12,16"

card title="Диаграмма рассеяния"
scatter id=cloud points="1,1.8|1.25,2.6|1.5,0.7|2,1.2|2.25,0.4|2.5,4.6|3,0.2|3.25,-0.8|3.5,0|4,0.6|4.25,1.1|4.5,0.7|5,0.1|5.25,1.6|5.5,1.5|6,3.9|6.25,1.3|6.5,0.4|7,1.9|7.25,4.3|7.5,3.2|8,6.2|8.25,6.7|8.5,4|9,2.3|9.25,6.7|9.5,6.9|10,5|10.25,6.8|10.5,4.3|11,9.2|11.25,8.6|11.5,8.3|12,10|12.25,5|12.5,7.2|13,9|13.25,9.5|13.5,6.6|14,5.4|14.25,8.9|14.5,5.2|15,10|15.25,5.1|15.5,8.2|16,9|16.25,6.5|16.5,9|17,9.7|17.25,8.8|17.5,12.5|18,12.8|18.25,13|18.5,8.5|19,7.5|19.25,10|19.5,8.1|20,12.8|20.25,9.7|20.5,8.8|21,10.5|21.25,11.3|21.5,13.6|22,12.3|22.25,11.1|22.5,13.8"

card title="Диаграмма Ганта"
gantt id=schedule tasks="Анализ,0,3|Код,2,6|Тесты,5,8|Релиз,8,10"
::end"#;

pub(super) const BUDGET: &str = r#"::vexel
card title="Бюджет по категориям"
donut values="42,34,24"
pair label="Грамматика" value="400"
progress value=400 max=1000
pair label="Свойства" value="1000"
progress value=1000 max=1000
pair label="Примеры" value="900"
progress value=900 max=1000

::end"#;

pub(super) const DIAGRAMS: &str = r#"::vexel
card title="Блок-схема"
flowchart nodes="start,45,0,Старт|ready,45,45,?Готово|retry,8,100,Повтор|done,82,100,Выход" edges="start,ready|ready,retry|ready,done"

card title="Сетевая диаграмма"
graph nodes="a,5,50,A|b,45,0,B|c,45,100,C|d,85,50,D" edges="a,b|a,c|b,d|c,d"
::end"#;

pub(super) const PANELS: &str = r#"::vexel
card title="ESP32-S3"
badge label="Микроконтроллер · 32 бита"
pair label="Архитектура" value="Xtensa LX7"
pair label="Ядра" value="2"
pair label="Частота" value="240 МГц"
pair label="SRAM" value="512 КБ"
divider
badge label="Wi-Fi · BLE · DMA"

card title="Rust и Python"
text variant=heading "Rust"
text variant=muted "Нативный код и контроль памяти."
text variant=heading "Python"
text variant=muted "Быстрое прототипирование и обработка данных."

card title="Установка Rust"
tabs labels="Linux|macOS|Windows" pages="sudo pacman -S rustup|brew install rustup|winget install Rustlang.Rustup" copy=true
::end"#;

pub(super) const RESULTS: &str = r#"::vexel
card title="Результаты проверок"
table id=checks columns="Проверка;Статус;мс" rows="Сборка;Готово;820|Тесты;Готово;35|Анализ;Готово;180"

card title="Предлагаемая правка"
diff path="src/settings.rs" lines="@ Настройки запуска|= struct Settings {|=     verbose: bool,|=     log_path: String,|=     cache: bool,|=     theme: Theme,|=     retries: u32,|= }|- let tick = 100;|+ let tick = 16;|= start(tick);"

card title="Ход работы"
timeline events="10:24,ok,Проект изучен|10:25,ok,Тест воспроизвёл сбой|10:26,run,Проверка исправления|10:27,wait,Подтверждение правки"

card title="Активность по дням"
heatmap columns="Пн;Вт;Ср;Чт;Пт" rows="Утро;День;Вечер" values="0;2;4;1;2|3;5;9;8;6|1;3;5;7;4"
::end"#;

pub(super) const ACTIONS: &str = r#"::vexel
card title="Файлы проекта"
tree id=files paths="Cargo.toml|src/lib.rs|src/render/draw.rs|src/render/buffer.rs|tests/layout.rs"
text id=files_selected variant=muted "Выберите файл"

card title="Найти команду"
filter_list id=commands placeholder="Поиск по названию" items="Запустить тесты|Собрать проект|Проверить стиль|Открыть документацию"
text id=commands_selected variant=muted "Выберите команду"

card title="Подтверждение"
confirm id=patch title="Применить изменение?" text="Будет обновлён интервал отрисовки. Остальные параметры сохранены." yes="Применить" no="Отмена"
::end"#;

pub(super) fn handle_event(app: &mut vexel::AppState, event: vexel_genui::GenEvent) {
    if event.action == "select" {
        let target = match event.id.as_str() {
            "files" => "files_selected",
            "commands" => "commands_selected",
            _ => return,
        };
        if let Some(value) = event.value {
            app.set_text(target, &format!("Выбрано: {value}"));
        }
        return;
    }
    update_dashboard(app, event);
}

pub(super) fn update_dashboard(app: &mut vexel::AppState, event: vexel_genui::GenEvent) {
    use vexel_genui::{Chart, set_chart};
    if event.action != "change" {
        return;
    }
    let Some(value) = event.value.and_then(|text| text.parse::<f64>().ok()) else {
        return;
    };
    match event.id.as_str() {
        "frequency" => {
            let fraction = value / 240.0;
            app.set_text(
                "relative_frequency_label.value",
                &format!("{:.1}%", fraction * 100.0),
            );
            set_chart(app, "relative_frequency", Chart::Progress(fraction));
        }
        "qspi" => {
            app.set_text("qspi_rate.value", &format!("{:.1} МБ/с", value / 2.0));
            set_chart(app, "qspi_bar", Chart::Progress(value / 80.0));
        }
        "cycles" => {
            let points = (0..=128)
                .map(|i| {
                    let x = f64::from(i) / 128.0;
                    (x, (x * value * std::f64::consts::TAU).sin())
                })
                .collect();
            set_chart(app, "signal", Chart::Line(points));
        }
        "interest" => {
            let points: Vec<_> = (0..=7)
                .map(|year| (f64::from(year), 10000.0 * (1.0 + value / 100.0).powi(year)))
                .collect();
            app.set_text("balance.value", &format!("{:.0} ₽", points[7].1));
            set_chart(app, "investment", Chart::Line(points));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexel::{AppState, render::Renderer};
    use vexel_genui::{GenEvent, Registry};

    #[test]
    fn gallery_mounts_new_examples_and_updates_the_signal() {
        let mut app = AppState::new();
        app.set_scrollable(0, true);
        let registry = Registry::new();
        for program in [
            RESULTS, ACTIONS, PANELS, DASHBOARD, CHARTS, DIAGRAMS, BUDGET,
        ] {
            registry.mount(&mut app, 0, program).unwrap();
        }
        let mut renderer = Renderer::new();
        let before = renderer.draw_frame(&app, 36, 160).cells.clone();
        update_dashboard(
            &mut app,
            GenEvent {
                id: "cycles".into(),
                action: "change".into(),
                value: Some("4".into()),
            },
        );
        assert!(renderer.draw_frame(&app, 36, 160).cells != before);
    }

    #[test]
    fn gallery_sections_reflow_without_repeating_cards() {
        use std::collections::HashSet;
        use vexel::{ElementData, layout::measure_tree};

        let mut app = AppState::new();
        app.set_scrollable(0, true);
        crate::build_widget_gallery(&mut app);
        let ids = [
            "gen_results",
            "gen_actions",
            "gen_widgets",
            "gen_dashboard",
            "gen_charts",
            "gen_diagrams",
        ];
        let groups = ids.map(|id| app.find_id(id).unwrap());
        let xy = app.find_id("gen_charts").unwrap();
        for id in [
            "signal",
            "investment",
            "math_plot",
            "columns",
            "cloud",
            "schedule",
        ] {
            let card = app.elements[app.find_id(id).unwrap()].parent;
            assert_eq!(app.elements[card].parent, xy, "{id}");
        }

        let mut titles = HashSet::new();
        for group in groups {
            for &card in &app.elements[group].children {
                let title = app.elements[card].children[0];
                let ElementData::LabelData(title) = &app.elements[title].data else {
                    panic!()
                };
                assert!(titles.insert(title.as_str()), "{title}");
            }
        }
        assert!(!titles.contains("Загрузка процессора") && !titles.contains("Формат GenUI"));
        for width in [32, 120] {
            let rects = measure_tree(&app, width, 40);
            for pair in groups.windows(2) {
                let (previous, next) = (rects[pair[0]], rects[pair[1]]);
                assert!(previous.y + previous.h < next.y);
            }
        }
    }
}
