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

pub(super) const DIAGRAM: &str = r#"::vexel
card title="Кадр Vexel"
diagram steps="Описание виджета|GenUI|AppState|Раскладка;Тема|Renderer|Buffer|Терминал"
::end"#;

pub(super) const NOTICES: &str = r#"::vexel
card title="Проверки Vexel"
notice kind=ok title="Сборка прошла" text="Примеры готовы к запуску."
notice kind=warn title="Узкий терминал" text="При сужении сетка переносит карточки."
notice kind=error title="Блок отклонён" text="В описании нет ::end."
::end"#;

pub(super) const HELP: &str = r#"::vexel
card title="Как это устроено"
faq mode=scroll questions="Что такое AppState?|Как работает diff?|Что задаёт Theme?" answers="В AppState хранится дерево элементов и состояние экрана.|Vexel сравнивает кадры и отправляет только изменения.|Тема задаёт фон, палитру и цвет выделения."

card title="Части интерфейса"
tabs labels="Тема|Макет|Кадр" pages="Theme задаёт цвета и фон.|Layout вычисляет размеры и координаты.|Buffer хранит символ и цвета каждой клетки."
::end"#;
