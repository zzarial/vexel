use unicode_width::UnicodeWidthChar;

use crate::style::Color;

// правая половина широкого чара: колонка занята экраном, печатать нельзя
pub(crate) const COVER: char = '\u{0}';

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self { ch: ' ', fg: Color::WHITE, bg: None, bold: false, italic: false, underline: false, strike: false }
    }
}

pub struct Buffer {//i = y * width + x
    pub width: u16,
    pub height: u16,
    pub cells: Vec<Cell>,
}

impl Buffer {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width as usize * height as usize],
        }
    }

    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        if x >= self.width || y >= self.height { return; }//за пределами экрана - обрезание
        let i = y as usize * self.width as usize + x as usize;
        if cell.ch.width() == Some(2) {
            // широкий чар затирает половинки соседей: иначе на экране останется мусор
            if x > 0 && self.cells[i - 1].ch.width() == Some(2) {
                self.cells[i - 1] = Cell { ch: ' ', ..self.cells[i - 1] };
            }
            if x + 1 < self.width {
                // COVER ложится на широкое начало: его правая половина очищается
                if self.cells[i + 1].ch.width() == Some(2) && x + 2 < self.width {
                    self.cells[i + 2] = Cell { ch: ' ', ..self.cells[i + 1] };
                }
                self.cells[i] = cell;
                self.cells[i + 1] = Cell { ch: COVER, ..cell };
            } else {
                self.cells[i] = Cell { ch: ' ', ..cell }; // широкий чар у края не влезает
            }
            return;
        }
        // запись в половину широкого чара: обе клетки сбрасываются в пробел,
        // иначе на экране остаётся мусор от половины
        if x > 0 && self.cells[i - 1].ch.width() == Some(2) {
            self.cells[i - 1] = Cell { ch: ' ', ..self.cells[i - 1] };
        }
        if x + 1 < self.width && self.cells[i + 1].ch == COVER {
            self.cells[i + 1] = Cell { ch: ' ', ..self.cells[i + 1] };
        }
        self.cells[i] = cell;
    }
}

// разница между кадрами: только изменившиеся ячейки
pub fn diff(old: &Buffer, new: &Buffer) -> Vec<(u16, u16, Cell)> {
    changed_cells(old, new).collect()
}

pub(super) fn changed_cells<'a>(old: &'a Buffer, new: &'a Buffer) -> impl Iterator<Item = (u16, u16, Cell)> + 'a {
    let width = usize::from(new.width);
    old.cells.iter().zip(&new.cells).enumerate().filter_map(move |(i, (old, new))| {
        (width != 0 && old != new).then(|| ((i % width) as u16, (i / width) as u16, *new))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide() -> Cell { Cell { ch: '你', ..Default::default() } }

    #[test]
    fn wide_char_marks_cover_cell() {
        let mut b = Buffer::new(4, 1);
        b.set(0, 0, wide());
        assert_eq!(b.cells[0].ch, '你');
        assert_eq!(b.cells[1].ch, COVER);
    }

    #[test]
    fn wide_char_over_leftover_clears_the_pair() {
        let mut b = Buffer::new(4, 1);
        b.set(0, 0, wide()); // 0=你 1=COVER
        b.set(1, 0, wide()); // запись в правую половину первого
        assert_eq!(b.cells[0].ch, ' ');
        assert_eq!(b.cells[1].ch, '你');
        assert_eq!(b.cells[2].ch, COVER);
    }

    #[test]
    fn cover_over_wide_char_clears_its_tail() {
        let mut b = Buffer::new(4, 1);
        b.set(0, 0, wide());
        b.set(2, 0, wide()); // 0=你 1=COVER 2=你 3=COVER
        b.set(1, 0, wide()); // COVER ложится на второй 你
        assert_eq!(b.cells[0].ch, ' ');
        assert_eq!(b.cells[1].ch, '你');
        assert_eq!(b.cells[2].ch, COVER);
        assert_eq!(b.cells[3].ch, ' ');
    }

    #[test]
    fn char_over_wide_half_clears_both() {
        let mut b = Buffer::new(4, 1);
        b.set(0, 0, wide());
        b.set(1, 0, Cell { ch: 'x', ..Default::default() });
        assert_eq!(b.cells[0].ch, ' ');
        assert_eq!(b.cells[1].ch, 'x');
    }
}
