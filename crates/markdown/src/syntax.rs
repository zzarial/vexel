use vexel::{Color, NamedColor, RichText, TextSpan, TextStyle};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Language {
    Plain,
    Rust,
    Python,
    Javascript,
    Typescript,
    Json,
    Shell,
}

impl Language {
    pub fn from_info(info: &str) -> Self {
        match info.split_whitespace().next().unwrap_or("").to_ascii_lowercase().as_str() {
            "rust" | "rs" => Self::Rust,
            "python" | "py" | "python3" => Self::Python,
            "javascript" | "js" => Self::Javascript,
            "typescript" | "ts" => Self::Typescript,
            "json" => Self::Json,
            "bash" | "sh" | "shell" | "zsh" => Self::Shell,
            _ => Self::Plain,
        }
    }

    pub fn highlight(self, text: String) -> RichText {
        let mut spans = Vec::new();
        let mut rest = text.as_str();
        let mut position = 0;
        while self != Self::Plain && !rest.is_empty() {
            let (length, color) = self.token(rest);
            let (token, tail) = rest.split_at(length);
            let end = position + token.chars().count();
            if let Some(color) = color {
                spans.push(TextSpan {
                    range: position..end,
                    color: Some(Color::Named(color)),
                    style: match color {
                        NamedColor::BrightBlack => TextStyle::Italic,
                        NamedColor::BrightMagenta => TextStyle::Bold,
                        _ => TextStyle::Normal,
                    },
                    background: None,
                    strike: false,
                });
            }
            position = end;
            rest = tail;
        }
        RichText { text, spans }
    }

    fn token(self, source: &str) -> (usize, Option<NamedColor>) {
        use NamedColor::*;
        let first = source.chars().next().unwrap();
        let slash_comments = matches!(self, Self::Rust | Self::Javascript | Self::Typescript);
        if (slash_comments && source.starts_with("//"))
            || (matches!(self, Self::Python | Self::Shell) && first == '#')
        {
            return (source.find('\n').unwrap_or(source.len()), Some(BrightBlack));
        }
        if slash_comments && let Some(body) = source.strip_prefix("/*") {
            return (body.find("*/").map_or(source.len(), |end| end + 4), Some(BrightBlack));
        }

        if first == '"'
            || (first == '\'' && self != Self::Json)
            || (first == '`' && matches!(self, Self::Javascript | Self::Typescript | Self::Shell))
        {
            let length = quoted(source, first, self);
            let key = source[length..].trim_start().starts_with(':')
                && matches!(self, Self::Json | Self::Javascript | Self::Typescript | Self::Python);
            return (length, Some(if key { Cyan } else { BrightGreen }));
        }
        if first.is_ascii_digit() {
            return (number(source), Some(BrightYellow));
        }
        if self == Self::Shell && first == '$' {
            let len = source[1..]
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(source.len() - 1);
            return (1 + len, Some(Cyan));
        }
        if first.is_alphabetic() || first == '_' {
            let len =
                source.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(source.len());
            let (word, tail) = source.split_at(len);
            let color = if self.is_keyword(word) {
                Some(BrightMagenta)
            } else if matches!(
                word,
                "true" | "false" | "null" | "True" | "False" | "None" | "undefined"
            ) {
                Some(BrightYellow)
            } else if tail.starts_with('(') || (self == Self::Rust && tail.starts_with('!')) {
                Some(BrightBlue)
            } else if first.is_uppercase() || (self == Self::Shell && tail.starts_with('=')) {
                Some(Cyan)
            } else {
                None
            };
            return (len, color);
        }
        (first.len_utf8(), None)
    }

    fn is_keyword(self, word: &str) -> bool {
        let words = match self {
            Self::Rust => {
                "as async await break const continue crate dyn else enum extern fn for if
                impl in let loop match mod move mut pub ref return self Self static struct super
                trait type unsafe use where while yield"
            }
            Self::Python => {
                "and as assert async await break case class continue def del elif else
                except finally for from global if import in is lambda match nonlocal not or pass
                raise return try while with yield"
            }
            Self::Shell => {
                "if then else elif fi case esac for in do done while until function
                export local return exit echo printf set source"
            }
            Self::Javascript | Self::Typescript => {
                "async await break case catch class const continue
                debugger default delete do else export extends finally for from function if import
                in instanceof let new of return static super switch this throw try typeof var void
                while with yield"
            }
            Self::Json | Self::Plain => return false,
        };
        words.split_ascii_whitespace().any(|key| key == word)
            || (self == Self::Typescript
                && matches!(
                    word,
                    "interface"
                        | "type"
                        | "enum"
                        | "as"
                        | "string"
                        | "number"
                        | "boolean"
                        | "any"
                        | "unknown"
                        | "never"
                        | "readonly"
                        | "implements"
                        | "private"
                        | "public"
                        | "protected"
                        | "keyof"
                        | "satisfies"
                ))
    }
}

fn quoted(source: &str, quote: char, language: Language) -> usize {
    if language == Language::Rust && quote == '\'' {
        let mut chars = source[1..].chars();
        if chars.next().is_some_and(|c| c == '_' || c.is_alphabetic()) && chars.next() != Some('\'')
        {
            return 1;
        }
    }
    let triple =
        language == Language::Python && (source.starts_with("'''") || source.starts_with("\"\"\""));
    let width = if triple { 3 } else { 1 };
    let delimiter = &source[..width];
    let mut escaped = false;
    for (offset, ch) in source[width..].char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' && !(language == Language::Shell && quote == '\'') {
            escaped = true;
        } else if ch == quote && source[width + offset..].starts_with(delimiter) {
            return offset + 2 * width;
        }
    }
    source.len()
}

fn number(source: &str) -> usize {
    let mut bytes = source.bytes().peekable();
    let mut length = 0;
    let hex = source.starts_with("0x") || source.starts_with("0X");
    if hex {
        bytes.next();
        bytes.next();
        length = 2;
    }
    while let Some(ch) = bytes.next() {
        if ch == b'.' && !bytes.peek().is_some_and(u8::is_ascii_digit) {
            break;
        }
        if !ch.is_ascii_digit() && !matches!(ch, b'_' | b'.') && !(hex && ch.is_ascii_hexdigit()) {
            break;
        }
        length += 1;
    }
    length
}
