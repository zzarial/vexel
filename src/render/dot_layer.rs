use std::{
    collections::BTreeMap,
    io::{self, Write},
    sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering},
    },
};

use crossterm::{QueueableCommand, cursor::MoveTo, terminal::window_size};

use crate::{Rgb, events::b64};

use super::Buffer;

/// Additional Braille dots in a separate color, placed over a text cell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DotLayer {
    pub mask: u8,
    pub color: Rgb,
}

pub(super) type DotLayers = BTreeMap<(u16, u16), DotLayer>;

#[derive(Default)]
pub(super) struct DotImages {
    kitty: bool,
    foot: bool,
    shown: BTreeMap<(u16, u16), (DotLayer, u32)>,
}

impl DotImages {
    pub fn new() -> Self {
        let term = std::env::var("TERM").unwrap_or_default();
        Self {
            kitty: term == "xterm-kitty",
            foot: matches!(term.as_str(), "foot" | "foot-extra"),
            ..Self::default()
        }
    }

    pub fn invalidate_foot(&mut self, back: &mut Buffer, front: &Buffer, dots: &DotLayers) {
        if self.foot {
            self.shown.retain(|&(x, y), (layer, _)| {
                if x >= back.width || y >= back.height {
                    return false;
                }
                let i = usize::from(y) * usize::from(back.width) + usize::from(x);
                if dots.get(&(x, y)) == Some(layer) && back.cells[i] == front.cells[i] {
                    return true;
                }
                // Reprinting the text cell clears its old sixel in foot.
                back.cells[i].ch = '\0';
                false
            });
        }
    }

    pub fn update(
        &mut self,
        out: &mut impl Write,
        dots: &DotLayers,
        reset: bool,
    ) -> io::Result<()> {
        if !self.kitty && !self.foot {
            return Ok(());
        }
        let cell_size = self.foot.then(|| {
            window_size().ok().map_or((10, 22), |size| {
                let w = size.width / size.columns.max(1);
                let h = size.height / size.rows.max(1);
                if w == 0 || h == 0 { (10, 22) } else { (w, h) }
            })
        });
        let mut obsolete = Vec::new();
        for (pos, &(layer, id)) in &self.shown {
            if reset || dots.get(pos) != Some(&layer) {
                if self.kitty {
                    remove(out, id)?;
                }
                obsolete.push(*pos);
            }
        }
        for pos in obsolete {
            self.shown.remove(&pos);
        }
        for (&(x, y), &layer) in dots {
            if self.shown.contains_key(&(x, y)) {
                continue;
            }
            out.queue(MoveTo(x, y))?;
            let id = if let Some((w, h)) = cell_size {
                sixel(out, layer, w, h)?;
                0
            } else {
                let id = next_id();
                write!(
                    out,
                    "\x1b_Ga=T,f=32,s=10,v=22,c=1,r=1,C=1,q=2,i={id};{}\x1b\\",
                    b64(&pixels(layer))
                )?;
                id
            };
            self.shown.insert((x, y), (layer, id));
        }
        Ok(())
    }

    pub fn clear(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.update(out, &DotLayers::new(), true)
    }
}

fn remove(out: &mut impl Write, id: u32) -> io::Result<()> {
    write!(out, "\x1b_Ga=d,d=I,i={id},q=2;\x1b\\")
}

fn next_id() -> u32 {
    static ID: OnceLock<AtomicU32> = OnceLock::new();
    let ids = ID.get_or_init(|| AtomicU32::new((std::process::id() & 0xffff) * 65536 + 1));
    loop {
        let id = ids.fetch_add(1, Ordering::Relaxed);
        if id != 0 {
            return id;
        }
    }
}

fn pixels(layer: DotLayer) -> [u8; 10 * 22 * 4] {
    // Reference cell for Kitty's 2×4 dot grid, scaled to the terminal cell on placement.
    let mut buffer = [0; 10 * 22 * 4];
    let rgb = [layer.color.r, layer.color.g, layer.color.b, 255];
    for (x, y) in positions(layer.mask) {
        for row in y..y + 2 {
            for col in x..x + 2 {
                let index = (row * 10 + col) * 4;
                buffer[index..index + 4].copy_from_slice(&rgb);
            }
        }
    }
    buffer
}

fn positions(mask: u8) -> impl Iterator<Item = (usize, usize)> {
    [
        (1, 2),
        (1, 8),
        (1, 13),
        (6, 2),
        (6, 8),
        (6, 13),
        (1, 18),
        (6, 18),
    ]
    .into_iter()
    .enumerate()
    .filter_map(move |(bit, pos)| (mask & (1 << bit) != 0).then_some(pos))
}

fn sixel(out: &mut impl Write, layer: DotLayer, w: u16, h: u16) -> io::Result<()> {
    let (w, h) = (usize::from(w), usize::from(h));
    let mut bands = vec![b'?'; w * h.div_ceil(6)];
    for (x, y) in positions(layer.mask) {
        let (left, top) = (x * w / 10, y * h / 22);
        let right = ((x + 2) * w / 10).max(left + 1);
        let bottom = ((y + 2) * h / 22).max(top + 1);
        for row in top..bottom {
            for col in left..right {
                let index = row / 6 * w + col;
                bands[index] = 63 + ((bands[index] - 63) | (1 << (row % 6)));
            }
        }
    }
    let Rgb { r, g, b } = layer.color;
    let pct = |v| (u16::from(v) * 100 + 127) / 255;
    write!(
        out,
        "\x1bP7;1q\"1;1;{w};{h}#1;2;{};{};{}#1",
        pct(r),
        pct(g),
        pct(b)
    )?;
    let used_bands = bands.iter().rposition(|&b| b != b'?').map_or(0, |i| i / w + 1);
    for (i, band) in bands.chunks_exact(w).take(used_bands).enumerate() {
        if i > 0 {
            out.write_all(b"-")?;
        }
        out.write_all(band)?;
    }
    out.write_all(b"\x1b\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_requested_pixels_are_opaque() {
        let color = Rgb {
            r: 68,
            g: 157,
            b: 171,
        };
        let pixels = pixels(DotLayer { mask: 0x24, color });
        assert_eq!(
            pixels.chunks_exact(4).filter(|pixel| pixel[3] != 0).count(),
            8
        );
        assert_eq!(
            &pixels[(13 * 10 + 1) * 4..(13 * 10 + 2) * 4],
            &[68, 157, 171, 255]
        );
    }

    #[test]
    fn dot_images_are_reused_and_erased_when_the_cell_leaves() {
        let mut images = DotImages {
            kitty: true,
            ..Default::default()
        };
        let mut out = Vec::new();
        let dots = DotLayers::from([(
            (2, 4),
            DotLayer {
                mask: 1,
                color: Rgb { r: 0, g: 1, b: 2 },
            },
        )]);
        images.update(&mut out, &dots, false).unwrap();
        let id = images.shown[&(2, 4)].1;
        assert!(
            String::from_utf8_lossy(&out)
                .contains(&format!("a=T,f=32,s=10,v=22,c=1,r=1,C=1,q=2,i={id};"))
        );
        out.clear();
        images.update(&mut out, &dots, false).unwrap();
        assert!(out.is_empty());
        images.update(&mut out, &DotLayers::new(), false).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("\x1b_Ga=d,d=I,i={id},q=2;\x1b\\")
        );
    }
}
