use unicode_width::UnicodeWidthChar;

// start is a character offset in the source text.
pub(crate) struct Row<'a> {
    pub text: &'a str,
    pub start: usize,
    pub len: usize,
}

// ширина чара в колонках; control — 0
pub(crate) fn char_width(ch: char) -> usize {
    ch.width().unwrap_or(0)
}

// ширина строки суммой ширин чаров: рендер рисует по чарам и выбрасывает
// нулевую ширину, поэтому ZWJ-последовательности занимают по чару на эмодзи.
// UnicodeWidthStr::width склеивает ZWJ-пары и расходится с отрисовкой
pub(crate) fn str_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

// чаровый offset внутри строки -> экранная колонка
pub(crate) fn col_of(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char_width).sum()
}

impl Row<'_> {
    // screen column -> character offset in the source text
    pub fn position(&self, column: usize) -> usize {
        let mut used = 0;
        for (index, ch) in self.text.chars().enumerate() {
            let cw = char_width(ch);
            if column < used + cw {
                return self.start + index;
            }
            used += cw;
        }
        self.start + self.len
    }
}

pub(crate) fn rows(text: &str, width: usize) -> impl Iterator<Item = Row<'_>> {
    let width = width.max(1);
    let mut offset = 0;
    text.split('\n').flat_map(move |line| {
        let mut start = offset;
        offset += line.chars().count() + 1;
        let mut rest = Some(line.strip_suffix('\r').unwrap_or(line));
        std::iter::from_fn(move || {
            let line = rest.take()?;
            let mut last_space = None;
            let mut used = 0;
            for (column, (byte, ch)) in line.char_indices().enumerate() {
                let cw = char_width(ch);
                if used + cw > width {
                    let mut end = if ch == ' ' { byte } else { last_space.unwrap_or(byte) };
                    if end == 0 {
                        // первый чар шире строки: режем по нему, иначе цикл не двигается
                        end = byte + ch.len_utf8();
                    }
                    let shown = &line[..end];
                    let tail = line[end..].trim_start_matches(' ');
                    let row = Row {
                        text: shown,
                        start,
                        len: shown.chars().count(),
                    };
                    start += row.len + line[end..].len() - tail.len();
                    rest = (!tail.is_empty()).then_some(tail);
                    return Some(row);
                }
                used += cw;
                if ch == ' ' && column > 0 && !line[..byte].ends_with(' ') {
                    last_space = Some(byte);
                }
            }
            Some(Row {
                text: line,
                start,
                len: line.chars().count(),
            })
        })
    })
}

// жёсткий перенос по колонкам (инпут): режем ровно на границе, без поиска пробелов
pub(crate) fn hard_rows(text: &str, width: usize) -> impl Iterator<Item = Row<'_>> {
    let width = width.max(1);
    let mut offset = 0;
    text.split('\n').flat_map(move |line| {
        let mut start = offset;
        offset += line.chars().count() + 1;
        let mut rest = Some(line.strip_suffix('\r').unwrap_or(line));
        std::iter::from_fn(move || {
            let line = rest.take()?;
            let mut used = 0;
            for (byte, ch) in line.char_indices() {
                let cw = char_width(ch);
                if used + cw > width {
                    let mut end = byte;
                    if end == 0 {
                        // первый чар шире строки: режем по нему, иначе цикл не двигается
                        end = ch.len_utf8();
                    }
                    let row = Row {
                        text: &line[..end],
                        start,
                        len: line[..end].chars().count(),
                    };
                    start += row.len;
                    rest = (!line[end..].is_empty()).then_some(&line[end..]);
                    return Some(row);
                }
                used += cw;
            }
            Some(Row {
                text: line,
                start,
                len: line.chars().count(),
            })
        })
    })
}

// чар-офсет -> (ряд, колонка) в жёсткой сетке
pub(crate) fn caret_cell(rows: &[Row<'_>], chars: usize) -> (usize, usize) {
    let mut row = 0;
    while row + 1 < rows.len() && rows[row].start + rows[row].len <= chars {
        row += 1;
    }
    let in_row = chars.saturating_sub(rows[row].start).min(rows[row].len);
    (row, col_of(rows[row].text, in_row))
}

// (ряд, колонка) -> чар-офсет; колонка за краем ряда зажимается его концом
pub(crate) fn caret_pos(rows: &[Row<'_>], row: usize, column: usize) -> usize {
    let row = row.min(rows.len().saturating_sub(1));
    rows[row].position(column)
}

// вертикальный шаг каретки: колонка зажимается в пределы ряда-цели.
// caret_pos дал бы «конец ряда» = позицию начала следующего, и каретка
// после Up оставалась бы визуально на той же строке
pub(crate) fn caret_step(rows: &[Row<'_>], row: usize, column: usize) -> usize {
    let row = row.min(rows.len().saturating_sub(1));
    let width = col_of(rows[row].text, rows[row].len);
    let column = if width == 0 { 0 } else { column.min(width - 1) };
    rows[row].position(column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_rows_keep_source_positions() {
        let result: Vec<_> = rows("мы шли  домой\r\n\nда\n", 4)
            .map(|r| (r.text, r.start, r.position(10)))
            .collect();
        assert_eq!(
            result,
            [
                ("мы", 0, 2),
                ("шли ", 3, 7),
                ("домо", 8, 12),
                ("й", 12, 13),
                ("", 15, 15),
                ("да", 16, 18),
                ("", 19, 19)
            ]
        );
    }

    #[test]
    fn rows_wrap_by_display_width() {
        let result: Vec<_> = rows("прив 你好", 6)
            .map(|r| (r.text, r.start, r.len))
            .collect();
        assert_eq!(result, [("прив", 0, 4), ("你好", 5, 2)]);
    }

    #[test]
    fn rows_single_wide_char_overflow() {
        let result: Vec<_> = rows("你", 1).map(|r| (r.text, r.start, r.len)).collect();
        assert_eq!(result, [("你", 0, 1)]);
    }

    #[test]
    fn rows_zero_width_keeps_column() {
        let result: Vec<_> = rows("e\u{301}x", 1)
            .map(|r| (r.text, r.start, r.len))
            .collect();
        assert_eq!(result, [("e\u{301}", 0, 2), ("x", 2, 1)]);
    }

    #[test]
    fn position_maps_columns_to_chars() {
        let row = rows("прив 你好", 20).next().unwrap();
        assert_eq!(row.position(5), 5);
        assert_eq!(row.position(6), 5);
        assert_eq!(row.position(7), 6);
        assert_eq!(row.position(9), 7);
    }

    #[test]
    fn hard_rows_wrap_by_display_width() {
        let result: Vec<_> = hard_rows("прив 你好", 6)
            .map(|r| (r.text, r.start, r.len))
            .collect();
        assert_eq!(result, [("прив ", 0, 5), ("你好", 5, 2)]);
    }

    #[test]
    fn hard_rows_keeps_empty_lines() {
        let result: Vec<_> = hard_rows("a\n\nb", 2)
            .map(|r| (r.text, r.start, r.len))
            .collect();
        assert_eq!(result, [("a", 0, 1), ("", 2, 0), ("b", 3, 1)]);
    }

    #[test]
    fn hard_rows_wide_char_at_line_end() {
        // широкий чар в самом конце: без очистки остатка итератор выдаёт лишнюю пустую строку
        let result: Vec<_> = hard_rows("你", 1).map(|r| (r.text, r.start, r.len)).collect();
        assert_eq!(result, [("你", 0, 1)]);
    }

    #[test]
    fn str_width_counts_chars_like_the_renderer() {
        // ZWJ-пара: рендер выбрасывает ZWJ и рисует два эмодзи по 2 колонки
        assert_eq!(str_width("👩‍💻"), 4);
    }
}
