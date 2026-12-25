// шаблон приложения на vexel
// cargo run --example app
mod components;

use std::io;
use vexel::AppState;

fn main() -> io::Result<()> {
    let mut app = AppState::new();

    app.push_child(components::output());
    app.push_sibling(components::input_box());

    app.run()
}
