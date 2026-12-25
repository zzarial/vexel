use std::io;
use std::time::Duration;

use crossterm::event;

use crate::events::{dispatch_run_event, read_terminal_event, tick};
use crate::render::Renderer;

use super::AppState;

impl AppState {
    pub fn run(&mut self) -> io::Result<()> {
        let mut renderer = Renderer::with_terminal_input()?;
        self.dirty = true;

        loop {
            tick(self);

            if self.dirty || renderer.size_changed() {
                renderer.render(self)?;
                self.dirty = false;
            }

            if event::poll(Duration::from_millis(16))?
                && let Some(event) = read_terminal_event()?
                && dispatch_run_event(event, self, &renderer).is_break()
            {
                return Ok(());
            }
        }
    }
}
