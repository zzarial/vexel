// cargo run --example hello_vexel
use vexel::{Element, ElementCode, AppState, Style, Event};
use vexel::render::Renderer;
use vexel::events::{poll_event, read_event, dispatch, tick};
use std::time::Duration;
use std::io;
use crossterm::{terminal::{disable_raw_mode}, cursor::Show, event::{EnableMouseCapture, DisableMouseCapture}, ExecutableCommand};

fn main() -> io::Result<()> {
    vexel::install_panic_hook();// паника не оставит сломанный терминал
    let mut app = AppState::new();
    let mut renderer = Renderer::new();
    let mut stdout = io::stdout();

    let style_button = Style { width: Some(20), height: Some(3), ..Default::default() };
    let code_button = ElementCode {
        on_click: Some(Box::new(|_event, app: &mut AppState| {
            app.delete_element(1);
            app.cursor = 0;
            app.push_child(Element::text("msg", "Hello Vexel!", Style::default()));
        })),
        on_key: None,
        on_render: None,
        ..Default::default()
    };
    let mut button = Element::button("hello", "hello", style_button);
    button.code = Some(code_button);
    app.push_child(button);

    // события → диспетчер → кадр
    stdout.execute(EnableMouseCapture)?;// без этого мышь не рабоатет
    loop {
        tick(&mut app);// покадровые таймеры (on_tick)
        if poll_event(Duration::from_millis(16)) {
            if let Some(ev) = read_event() {
                match ev {
                    Event::Escape => break,
                    _ => dispatch(ev, &mut app, &renderer),
                }
            }
        }
        // кадр только когда экран менялся (dirty) или был ресайз
        if app.dirty || renderer.size_changed() {
            renderer.render(&app)?;
            app.dirty = false;
        }
    }

    // вернуть терминал в норму
    disable_raw_mode()?;
    stdout.execute(Show)?;
    stdout.execute(DisableMouseCapture)?;
    Ok(())
}
