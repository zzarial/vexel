use crate::app::AppState;
use crate::render::Renderer;

pub(super) fn scroll(app: &mut AppState, renderer: &Renderer, x: u16, y: u16, delta: i16) {
    let Some(mut index) = renderer.hit_test(x, y) else {
        return;
    };
    if app
        .overlay
        .is_some_and(|overlay| !app.overlay_mode.scroll && !app.is_inside(index, overlay))
    {
        return;
    }

    loop {
        if let Some(offset) = app.scroll_offsets.get(&index) {
            let max = renderer.max_scroll(index);
            let current = offset.get().clamp(0, max);
            let next = (current + i64::from(delta)).clamp(0, max);
            if next != current {
                offset.set(next);
                app.dirty = true;
                return;
            }
        }

        if index == 0 || app.overlay == Some(index) {
            return;
        }
        index = app.elements[index].parent;
    }
}
