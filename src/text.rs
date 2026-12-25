// start is a character offset in the source text.
pub(crate) struct Row<'a> {
    pub text: &'a str,
    pub start: usize,
    pub len: usize,
}

impl Row<'_> {
    pub fn position(&self, column: usize) -> usize {
        self.start + column.min(self.len)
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
            for (column, (byte, ch)) in line.char_indices().enumerate() {
                if column == width {
                    let end = if ch == ' ' {
                        byte
                    } else {
                        last_space.unwrap_or(byte)
                    };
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
}
