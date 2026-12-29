use super::component::{Component, ComponentData, TextVariant};

#[derive(Debug)]
pub(super) enum Record {
    Component(Component),
    CardEnd,
}

#[derive(Debug)]
pub struct GenError {
    pub line: usize,
    pub message: String,
}

pub(super) fn parse(source: &str) -> (Vec<Record>, Vec<GenError>) {
    let mut records = Vec::new();
    let mut errors = Vec::new();
    let mut block = Vec::new();
    let mut opening = None;

    for (index, raw) in source.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim();
        if let Some(directive) = line.strip_prefix("::") {
            match directive.trim() {
                "vexel" => {
                    if let Some(line) = opening.replace(line_no) {
                        errors.push(unclosed_block(line));
                        block.clear();
                    }
                }
                "end" => {
                    if opening.take().is_some() {
                        records.append(&mut block);
                        records.push(Record::CardEnd);
                    }
                }
                _ if opening.is_some() => errors.push(GenError {
                    line: line_no,
                    message: format!("неизвестная директива ::{directive}"),
                }),
                _ => {}
            }
        } else if opening.is_some() {
            if line.is_empty() {
                block.push(Record::CardEnd);
            } else {
                match parse_record(line, line_no) {
                    Ok(component) => block.push(Record::Component(component)),
                    Err(message) => errors.push(GenError { line: line_no, message }),
                }
            }
        }
    }
    if let Some(line) = opening {
        errors.push(unclosed_block(line));
    }
    (records, errors)
}

fn unclosed_block(line: usize) -> GenError {
    GenError { line, message: "незавершённый блок ::vexel: нет ::end".into() }
}

fn parse_record(line: &str, line_no: usize) -> Result<Component, String> {
    let tokens = tokenize(line)?;
    let name = match tokens.first() {
        Some(Tok::Bare(name)) => name.clone(),
        Some(Tok::KV(..)) => return Err("запись не может начинаться с ключа".into()),
        None => return Err("пустая запись".into()),
    };
    let mut fields = Fields::new(tokens.into_iter().skip(1).collect());
    if fields.dup_id {
        return Err(format!("{name}: id указан дважды"));
    }
    let data = match name.as_str() {
        "card" => ComponentData::Card { title: fields.take_str("title", "card")? },
        "text" => {
            let text = fields.take_str("text", "text")?;
            let variant = if fields.has_key("variant") {
                match fields.take_nonempty("variant", "text")?.as_str() {
                    "body" => TextVariant::Body,
                    "heading" => TextVariant::Heading,
                    "muted" => TextVariant::Muted,
                    _ => return Err("text.variant: ожидаю body, heading или muted".into()),
                }
            } else {
                TextVariant::default()
            };
            let background = if fields.has_key("background") {
                Some(fields.take_nonempty("background", "text")?)
            } else {
                None
            };
            ComponentData::Text { text, variant, background }
        },
        "stat" => ComponentData::Stat {
            title: fields.take_str("title", "stat")?,
            value: fields.take_str("value", "stat")?,
        },
        "bar" => ComponentData::Bar {
            label: fields.take_str("label", "bar")?,
            value: fields.take_u32("value", "bar")?,
            max: fields.take_u32("max", "bar")?,
        },
        "button" => ComponentData::Button {
            label: fields.take_str("label", "button")?,
            action: fields.take_str("action", "button")?,
        },
        "checkbox" => ComponentData::Checkbox {
            label: fields.take_str("label", "checkbox")?,
            checked: fields.take_bool("checked", "checkbox")?,
        },
        "input" => ComponentData::Input { placeholder: fields.take_str("placeholder", "input")? },
        "pair" => ComponentData::Pair {
            label: fields.take_nonempty("label", "pair")?,
            value: fields.take_nonempty("value", "pair")?,
            total: fields.has_key("total") && fields.take_bool("total", "pair")?,
        },
        "divider" => ComponentData::Divider,
        "badge" => ComponentData::Badge { label: fields.take_nonempty("label", "badge")? },
        "todo" => {
            let labels = fields.take_nonempty("items", "todo")?;
            let mut items: Vec<_> = labels.split('|').map(|label| (label.trim().to_owned(), false)).collect();
            if items.iter().any(|(label, _)| label.is_empty()) {
                return Err("todo.items: нужны непустые пункты через |".into());
            }
            if fields.has_key("checked") {
                for number in fields.take_nonempty("checked", "todo")?.split(',') {
                    let index = number.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                    let Some((_, checked)) = index.and_then(|i| items.get_mut(i)) else {
                        return Err(format!("todo.checked: номер должен быть от 1 до {}", items.len()));
                    };
                    *checked = true;
                }
            }
            ComponentData::Todo { items }
        }
        "diagram" => {
            let steps = fields.take_nonempty("steps", "diagram")?;
            let stages: Vec<Vec<String>> = steps.split('|')
                .map(|stage| stage.split(';').map(|node| node.trim().to_owned()).collect())
                .collect();
            if stages.iter().flatten().any(String::is_empty) {
                return Err("diagram.steps: пустой узел".into());
            }
            ComponentData::Diagram { stages }
        }
        "quiz" => {
            let question = fields.take_nonempty("question", "quiz")?;
            let options_text = fields.take_nonempty("options", "quiz")?;
            let options: Vec<_> = options_text.split('|').map(str::trim).map(str::to_owned).collect();
            if options.len() < 2 || options.iter().any(String::is_empty) {
                return Err("quiz: нужны хотя бы два непустых варианта через |".into());
            }
            let correct = fields.take_u32("correct", "quiz")? as usize;
            if correct == 0 || correct > options.len() {
                return Err(format!("quiz.correct: ожидаю номер от 1 до {}", options.len()));
            }
            let explanation = if fields.has_key("explanation") {
                Some(fields.take_nonempty("explanation", "quiz")?)
            } else {
                None
            };
            ComponentData::Quiz { question, options, correct: correct - 1, explanation }
        }
        _ => {
            let data = ComponentData::Custom {
                name: name.clone(),
                primary: fields.primary.take(),
                kv: std::mem::take(&mut fields.kv),
            };
            return Ok(Component { id: fields.id, line: line_no, data });
        }
    };
    fields.reject_extras(&name)?;
    Ok(Component { id: fields.id, line: line_no, data })
}

enum Tok {
    KV(String, String),
    Bare(String),
}

struct Fields {
    id: Option<String>,
    dup_id: bool,
    primary: Option<String>,
    kv: Vec<(String, String)>,
}

impl Fields {
    fn new(tokens: Vec<Tok>) -> Self {
        let mut f = Self { id: None, dup_id: false, primary: None, kv: Vec::new() };
        for token in tokens {
            match token {
                Tok::KV(k, v) if k == "id" => {
                    if f.id.is_some() {
                        f.dup_id = true;
                    }
                    f.id = Some(v);
                }
                Tok::KV(k, v) => f.kv.push((k, v)),
                Tok::Bare(v) => {
                    if f.primary.is_none() { f.primary = Some(v); } else { f.kv.push((String::new(), v)); }
                }
            }
        }
        f
    }

    fn take_str(&mut self, key: &str, tpl: &str) -> Result<String, String> {
        if let Some(pos) = self.kv.iter().position(|(k, _)| k == key) {
            return Ok(self.kv.remove(pos).1);
        }
        self.primary.take().ok_or_else(|| format!("{tpl}: нет ключа {key}"))
    }

    fn has_key(&self, key: &str) -> bool {
        self.kv.iter().any(|(k, _)| k == key)
    }

    fn take_nonempty(&mut self, key: &str, tpl: &str) -> Result<String, String> {
        let value = self.take_str(key, tpl)?;
        if value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(format!("{tpl}.{key}: ожидаю непустой текст без управляющих символов"));
        }
        Ok(value)
    }

    fn take_u32(&mut self, key: &str, tpl: &str) -> Result<u32, String> {
        let v = self.take_str(key, tpl)?;
        v.parse().map_err(|_| format!("{tpl}.{key}: не число \"{v}\""))
    }

    fn take_bool(&mut self, key: &str, tpl: &str) -> Result<bool, String> {
        let v = self.take_str(key, tpl)?;
        match v.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("{tpl}.{key}: ожидаю true/false, получено \"{v}\"")),
        }
    }

    fn reject_extras(&self, tpl: &str) -> Result<(), String> {
        // позиционное значение, перекрытое ключом или лишнее, — неоднозначность
        if self.primary.is_some() {
            return Err(format!("{tpl}: лишнее значение без ключа"));
        }
        if let Some((k, _)) = self.kv.first() {
            if k.is_empty() {
                return Err(format!("{tpl}: лишнее значение без ключа"));
            }
            return Err(format!("{tpl}: неизвестный ключ {k}"));
        }
        Ok(())
    }
}

struct Word {
    key: String,
    val: String,
    eq: bool,
    val_mode: bool,
    in_quotes: bool,
}

impl Word {
    fn new() -> Self {
        Self {
            key: String::new(),
            val: String::new(),
            eq: false,
            val_mode: false,
            in_quotes: false,
        }
    }

    fn into_token(self) -> Result<Tok, String> {
        if self.in_quotes {
            return Err("незакрытая кавычка".into());
        }
        if self.eq {
            if self.key.is_empty() {
                return Err("пустой ключ".into());
            }
            Ok(Tok::KV(self.key, self.val))
        } else if self.val_mode {
            Ok(Tok::Bare(self.val))
        } else {
            Ok(Tok::Bare(self.key))
        }
    }
}

fn tokenize(line: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut word: Option<Word> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, ' ' | '\t') && !word.as_ref().is_some_and(|w| w.in_quotes) {
            if let Some(w) = word.take() {
                out.push(w.into_token()?);
            }
            continue;
        }
        let w = word.get_or_insert_with(Word::new);
        let is_val = w.eq || w.val_mode;
        match c {
            '"' => {
                if !is_val {
                    w.val_mode = true;
                }
                w.in_quotes = !w.in_quotes;
            }
            '\\' if w.in_quotes => match chars.peek() {
                Some('"') | Some('\\') => w.val.push(chars.next().unwrap()),
                _ => w.val.push('\\'),
            },
            '=' if !w.in_quotes && !w.eq && !w.val_mode => w.eq = true,
            _ => {
                if is_val {
                    w.val.push(c);
                } else {
                    w.key.push(c);
                }
            }
        }
    }
    if let Some(w) = word.take() {
        out.push(w.into_token()?);
    }
    Ok(out)
}
