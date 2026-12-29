#[derive(Debug, Default)]
pub enum TextVariant {
    #[default]
    Body,
    Heading,
    Muted,
}

#[derive(Debug)]
pub struct Component {
    pub id: Option<String>,
    pub line: usize,
    pub data: ComponentData,
}

#[derive(Debug)]
pub enum ComponentData {
    //widgets
    Card { title: String },
    Stat { title: String, value: String },
    Bar { label: String, value: u32, max: u32 },
    //components
    Text { text: String, variant: TextVariant, background: Option<String> },
    Button { label: String, action: String },
    Checkbox { label: String, checked: bool },
    Input { placeholder: String },
    Pair { label: String, value: String, total: bool },
    Divider,
    Badge { label: String },
    Todo { items: Vec<(String, bool)> },
    Diagram { stages: Vec<Vec<String>> },
    Quiz {
        question: String,
        options: Vec<String>,
        correct: usize,
        explanation: Option<String>,
    },
    Custom {
        name: String,
        primary: Option<String>,
        kv: Vec<(String, String)>,
    },
}

impl ComponentData {
    pub fn useplate(&self) -> &str {
        match self {
            Self::Card { .. } => "card",
            Self::Text { .. } => "text",
            Self::Stat { .. } => "stat",
            Self::Bar { .. } => "bar",
            Self::Button { .. } => "button",
            Self::Checkbox { .. } => "checkbox",
            Self::Input { .. } => "input",
            Self::Pair { .. } => "pair",
            Self::Divider => "divider",
            Self::Badge { .. } => "badge",
            Self::Todo { .. } => "todo",
            Self::Diagram { .. } => "diagram",
            Self::Quiz { .. } => "quiz",
            Self::Custom { name, .. } => name,
        }
    }
}

// {id, action, value}
#[derive(Debug)]
pub struct GenEvent {
    pub id: String,
    pub action: String,
    pub value: Option<String>,
}
