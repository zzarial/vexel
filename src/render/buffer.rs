use crate::style::Color;

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {//символ
    pub ch: char,
    pub fg: Color,
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self { ch: ' ', fg: Color::WHITE, bg: None, bold: false, italic: false, underline: false }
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
        self.cells[i] = cell;
    }
}

// разница между кадрами: только изменившиеся ячейки
pub fn diff(old: &Buffer, new: &Buffer) -> Vec<(u16, u16, Cell)> {//сравнение прошлого и текущего кадров
    let mut out = Vec::new();
    if new.width == 0 { return out; } // деление на ширину ниже
    // буферы разного размера бывают только сразу после ресайза, render их сбрасывает
    let len = old.cells.len().min(new.cells.len());
    for i in 0..len {
        if old.cells[i] != new.cells[i] {
            let x = (i % new.width as usize) as u16;
            let y = (i / new.width as usize) as u16;
            out.push((x, y, new.cells[i]));
        }
    }
    out
}
