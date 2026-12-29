use std::io;

use vexel::{AppState, Color, Element, NamedColor, Style, TextStyle};
use vexel_genui::Registry;

#[path = "genui/widgets.rs"]
mod gen_widgets;

fn main() -> io::Result<()> {
    let mut app = AppState::new();
    app.set_scrollable(0, true);
    build_widget_gallery(&mut app);
    app.run()
}

fn build_widget_gallery(app: &mut AppState) {
    let mut registry = Registry::new();
    registry.on_event(gen_widgets::handle_event);
    for (id, title, columns, programs) in [
        (
            "gen_results",
            "Данные и правки",
            4,
            &[gen_widgets::RESULTS][..],
        ),
        (
            "gen_actions",
            "Выбор и действия",
            3,
            &[gen_widgets::ACTIONS][..],
        ),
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
