use vexel::{Color, NamedColor, RichText, TextSpan, TextStyle};

#[derive(Clone, Copy, Default, PartialEq)]
struct Format {
    bold: bool,
    italic: bool,
    strike: bool,
    link: bool,
    code: bool,
}

impl Format {
    fn style(self) -> TextStyle {
        match (self.bold, self.italic, self.link) {
            (false, false, false) => TextStyle::Normal,
            (true, false, false) => TextStyle::Bold,
            (false, true, false) => TextStyle::Italic,
            (true, true, false) => TextStyle::BoldItalic,
            (false, false, true) => TextStyle::Underline,
            (true, false, true) => TextStyle::BoldUnderline,
            (false, true, true) => TextStyle::ItalicUnderline,
            (true, true, true) => TextStyle::BoldItalicUnderline,
        }
    }

    fn apply(&mut self, marker: &str) {
        match marker {
            "**" | "__" => self.bold = true,
            "*" | "_" => self.italic = true,
            "~~" => self.strike = true,
            _ => {}
        }
    }
}

#[derive(Default)]
struct Output {
    rich: RichText,
    position: usize,
}

impl Output {
    fn push(&mut self, text: &str, format: Format) {
        if text.is_empty() {
            return;
        }
        let start = self.position;
        self.position += text.chars().count();
        self.rich.text.push_str(text);
        if format == Format::default() {
            return;
        }
        let color = if format.code {
            Some(Color::Named(NamedColor::BrightMagenta))
        } else if format.link {
            Some(Color::Named(NamedColor::BrightBlue))
        } else {
            None
        };
        let style = format.style();
        if let Some(last) = self.rich.spans.last_mut()
            && last.range.end == start
            && last.color == color
            && last.style == style
            && last.strike == format.strike
        {
            last.range.end = self.position;
            return;
        }
        self.rich.spans.push(TextSpan {
            range: start..self.position,
            style,
            color,
            background: None,
            strike: format.strike,
        });
    }
}

enum Token<'a> {
    Text(&'a str),
    Code(&'a str),
    Link(&'a str),
    Open(&'a str),
    Close,
}

pub(super) fn parse(source: &str) -> RichText {
    let mut output = Output::default();
    render(source, Format::default(), &mut output);
    output.rich
}

fn render(source: &str, mut format: Format, output: &mut Output) {
    let mut formats = Vec::new();
    for token in tokenize(source, !format.link) {
        match token {
            Token::Text(text) => output.push(text, format),
            Token::Code(code) => output.push(code, Format { code: true, ..format }),
            Token::Link(label) => render(label, Format { link: true, ..format }, output),
            Token::Open(marker) => {
                formats.push(format);
                format.apply(marker);
            }
            Token::Close => format = formats.pop().unwrap(),
        }
    }
}

fn tokenize(source: &str, links: bool) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut open: Vec<(&str, usize)> = Vec::new();
    let mut rest = source;
    while !rest.is_empty() {
        let first = rest.as_bytes()[0];
        let before = source[..source.len() - rest.len()].chars().next_back();
        if first == b'\\' && rest.as_bytes().get(1).is_some_and(u8::is_ascii_punctuation) {
            tokens.push(Token::Text(&rest[1..2]));
            rest = &rest[2..];
            continue;
        }
        if first == b'`' {
            let ticks = rest.bytes().take_while(|&b| b == first).count();
            let body = &rest[ticks..];
            if let Some((text, tail)) = code_span(body, ticks) {
                tokens.push(Token::Code(text));
                rest = tail;
            } else {
                tokens.push(Token::Text(&rest[..ticks]));
                rest = body;
            }
            continue;
        }
        if links && let Some((label, tail)) = link(rest) {
            tokens.push(Token::Link(label));
            rest = tail;
            continue;
        }
        if matches!(first, b'*' | b'_' | b'~') {
            let count = rest.bytes().take_while(|&b| b == first).count();
            let after = rest[count..].chars().next();
            let word = first == b'_'
                && before.is_some_and(char::is_alphanumeric)
                && after.is_some_and(char::is_alphanumeric);
            let can_close = !word && before.is_some_and(|c| !c.is_whitespace());
            let can_open = !word && after.is_some_and(|c| !c.is_whitespace());
            let mut run = &rest[..count];
            while !run.is_empty() {
                if can_close
                    && let Some(&(marker, index)) = open.last()
                    && run.starts_with(marker)
                {
                    open.pop();
                    tokens[index] = Token::Open(marker);
                    tokens.push(Token::Close);
                    run = &run[marker.len()..];
                } else {
                    let marker = &run[..run.len().min(2)];
                    if can_open && marker != "~" {
                        open.push((marker, tokens.len()));
                    }
                    tokens.push(Token::Text(marker));
                    run = &run[marker.len()..];
                }
            }
            rest = &rest[count..];
            continue;
        }
        let end = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| "\\`*_~[<!".contains(*c))
            .map_or(rest.len(), |(i, _)| i);
        tokens.push(Token::Text(&rest[..end]));
        rest = &rest[end..];
    }
    tokens
}

fn code_span(body: &str, ticks: usize) -> Option<(&str, &str)> {
    let mut tail = body;
    while let Some(start) = tail.find('`') {
        tail = &tail[start..];
        let len = tail.bytes().take_while(|&b| b == b'`').count();
        if len == ticks {
            let text = &body[..body.len() - tail.len()];
            let text = if text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty() {
                &text[1..text.len() - 1]
            } else {
                text
            };
            return Some((text, &tail[len..]));
        }
        tail = &tail[len..];
    }
    None
}

fn link(source: &str) -> Option<(&str, &str)> {
    if let Some(body) = source.strip_prefix('<') {
        let (url, tail) = body.split_once('>')?;
        return ((url.starts_with("https://") || url.starts_with("http://"))
            && !url.contains(char::is_whitespace))
        .then_some((url, tail));
    }
    let body = source.strip_prefix('!').unwrap_or(source).strip_prefix('[')?;
    let (label, destination) = body.split_once("](")?;
    if label.contains('[') || label.contains(']') {
        return None;
    }
    let mut depth = 1;
    let mut escaped = false;
    for (index, ch) in destination.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((label, &destination[index + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}
