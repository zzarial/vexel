use super::{inline, table::Table};
use vexel_genui::Language;
use vexel::RichText;

pub(super) struct Block {
    pub line: usize,
    pub gap: bool,
    pub kind: Kind,
}

pub(super) enum Kind {
    Paragraph(RichText),
    Heading(usize, RichText),
    Quote(RichText),
    Item(usize, RichText),
    Checkbox(usize, bool, String),
    Rule,
    Code(RichText),
    Table(Table),
    Widget(String),
    Unclosed,
}

struct Fence {
    line: usize,
    marker: char,
    length: usize,
    widget: bool,
    language: Language,
    body: String,
}

impl Fence {
    fn opening(line: usize, text: &str) -> Option<Self> {
        let marker = text.chars().next()?;
        if !matches!(marker, '`' | '~') {
            return None;
        }
        let length = text.chars().take_while(|&ch| ch == marker).count();
        let info = text[length..].trim();
        if length < 3 || (marker == '`' && info.contains('`')) {
            return None;
        }
        let language = Language::from_info(info);
        Some(Self { line, marker, length, widget: info == "vex", language, body: String::new() })
    }

    fn closes(&self, text: &str) -> bool {
        let marker = text.trim();
        marker.len() >= self.length && marker.chars().all(|ch| ch == self.marker)
    }

    fn code(&self, partial: &str) -> Kind {
        let mut text = self.body.clone();
        if partial.is_empty() {
            text.pop();
        } else {
            text.push_str(partial);
        }
        Kind::Code(self.language.highlight(text))
    }
}

#[derive(Default)]
pub(super) struct Parser {
    line: usize,
    partial: String,
    paragraph: String,
    start: usize,
    fence: Option<Fence>,
    table: Option<Table>,
    gap: bool,
}

impl Parser {
    pub fn feed(&mut self, chunk: &str, end: bool, mut emit: impl FnMut(Block)) {
        let line_before = self.line;
        for piece in chunk.split_inclusive('\n') {
            self.partial.push_str(piece);
            if piece.ends_with('\n') {
                self.partial.pop();
                let line = std::mem::take(&mut self.partial);
                self.accept(line.trim_end_matches('\r'), &mut emit);
            }
        }
        if end {
            if !self.partial.is_empty() {
                let line = std::mem::take(&mut self.partial);
                self.accept(line.trim_end_matches('\r'), &mut emit);
            }
            self.flush(&mut emit);
            if let Some(fence) = self.fence.take() {
                let kind = if fence.widget { Kind::Unclosed } else { fence.code("") };
                self.send(fence.line, kind, &mut emit);
            }
        } else if self.table.is_none() || self.line != line_before {
            self.preview(emit);
        }
    }

    fn send(&mut self, line: usize, kind: Kind, emit: &mut impl FnMut(Block)) {
        emit(Block { line, gap: self.gap, kind });
        self.gap = false;
    }

    fn flush(&mut self, emit: &mut impl FnMut(Block)) {
        if let Some(table) = self.table.take() {
            self.send(self.start, Kind::Table(table), emit);
        }
        if !self.paragraph.is_empty() {
            let rich = inline::parse(self.paragraph.trim_end());
            self.send(self.start, Kind::Paragraph(rich), emit);
            self.paragraph.clear();
        }
    }

    fn accept(&mut self, raw: &str, emit: &mut impl FnMut(Block)) {
        self.line += 1;
        if let Some(fence) = &mut self.fence {
            if fence.closes(raw) {
                let fence = self.fence.take().unwrap();
                let kind = if fence.widget { Kind::Widget(fence.body) } else { fence.code("") };
                self.send(fence.line, kind, emit);
            } else {
                fence.body.push_str(raw);
                fence.body.push('\n');
            }
            return;
        }

        let text = raw.trim();
        let fence = Fence::opening(self.line, text);
        let single = single_line(raw);
        if let Some(table) = &mut self.table {
            if !text.is_empty() && fence.is_none() && single.is_none() {
                table.push(text);
                return;
            }
            self.flush(emit);
        }
        if text.is_empty() {
            self.flush(emit);
            self.gap = self.line > 1;
        } else if let Some(fence) = fence {
            self.flush(emit);
            self.fence = Some(fence);
        } else if !self.paragraph.is_empty()
            && self.start + 1 == self.line
            && let Some(table) = Table::parse(&self.paragraph, text)
        {
            self.paragraph.clear();
            self.table = Some(table);
        } else if !self.paragraph.is_empty()
            && let Some(level) = setext(text)
        {
            let rich = inline::parse(self.paragraph.trim_end());
            self.send(self.start, Kind::Heading(level, rich), emit);
            self.paragraph.clear();
        } else if let Some(kind) = single {
            self.flush(emit);
            self.send(self.line, kind, emit);
        } else {
            if self.paragraph.is_empty() {
                self.start = self.line;
            }
            append_line(&mut self.paragraph, raw);
        }
    }

    fn preview(&mut self, mut emit: impl FnMut(Block)) {
        let raw = self.partial.trim_end_matches('\r');
        let text = raw.trim();
        if let Some(fence) = &self.fence {
            if !fence.widget {
                let partial = if text.chars().all(|ch| ch == fence.marker) { "" } else { raw };
                emit(Block { line: fence.line, gap: self.gap, kind: fence.code(partial) });
            }
            return;
        }
        if let Some(table) = &self.table {
            emit(Block { line: self.start, gap: self.gap, kind: Kind::Table(table.clone()) });
            return;
        }

        // A partial prefix may still become a fence, list marker or Setext underline.
        let uncertain = text.is_empty()
            || Fence::opening(self.line + 1, text).is_some()
            || text.chars().all(|c| matches!(c, '`' | '~' | '#' | '=' | '-' | '*' | '_' | '+'))
            || (!self.paragraph.is_empty()
                && text.trim_end_matches(['.', ')']).bytes().all(|b| b.is_ascii_digit()));
        if !uncertain
            && let Some(kind) = single_line(raw)
            && !matches!(kind, Kind::Rule)
        {
            self.flush(&mut emit);
            if !matches!(kind, Kind::Checkbox(..)) {
                emit(Block { line: self.line + 1, gap: self.gap, kind });
            }
            return;
        }
        let mut source = self.paragraph.clone();
        if !uncertain {
            append_line(&mut source, raw);
        }
        if !source.is_empty() {
            let line = if self.paragraph.is_empty() { self.line + 1 } else { self.start };
            emit(Block {
                line,
                gap: self.gap,
                kind: Kind::Paragraph(inline::parse(source.trim_end())),
            });
        }
    }
}

fn append_line(source: &mut String, raw: &str) {
    if !source.is_empty() {
        if source.ends_with("  ") || source.ends_with('\\') {
            if source.ends_with('\\') {
                source.pop();
            }
            source.truncate(source.trim_end().len());
            source.push('\n');
        } else {
            source.truncate(source.trim_end().len());
            source.push(' ');
        }
    }
    source.push_str(raw.trim_start());
}

fn setext(text: &str) -> Option<usize> {
    if text.bytes().all(|b| b == b'=') {
        Some(1)
    } else if text.bytes().all(|b| b == b'-') {
        Some(2)
    } else {
        None
    }
}

fn single_line(raw: &str) -> Option<Kind> {
    let text = raw.trim();
    let hashes = text.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes)
        && (text.len() == hashes || text[hashes..].starts_with(char::is_whitespace))
    {
        let title = &text[hashes..];
        let stripped = title.trim_end_matches('#');
        let title = if stripped.ends_with(char::is_whitespace) { stripped } else { title };
        return Some(Kind::Heading(hashes, inline::parse(title.trim())));
    }
    if let Some(quote) = text.strip_prefix('>') {
        return Some(Kind::Quote(inline::parse(&format!("│ {}", quote.trim_start()))));
    }
    if let Some(marker @ ('-' | '*' | '_')) = text.chars().next()
        && text.chars().all(|c| c == marker || c.is_whitespace())
        && text.matches(marker).count() >= 3
    {
        return Some(Kind::Rule);
    }
    let (prefix, rest) = text.split_once(char::is_whitespace)?;
    let bullet = match prefix {
        "-" | "+" | "*" => "•",
        _ => {
            let number = prefix.strip_suffix(['.', ')'])?;
            if number.is_empty() || number.len() > 9 || !number.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            prefix
        }
    };
    let indent = raw.len() - raw.trim_start().len();
    let rest = rest.trim_start();
    if let Some((check @ ("[ ]" | "[x]" | "[X]"), label)) = rest.get(..3).zip(rest.get(3..))
        && (label.is_empty() || label.starts_with(char::is_whitespace))
    {
        return Some(Kind::Checkbox(indent, check != "[ ]", inline::parse(label.trim()).text));
    }
    Some(Kind::Item(indent, inline::parse(&format!("{bullet} {rest}"))))
}
