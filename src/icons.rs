use std::collections::HashMap;
use std::fmt;
use std::process::Command;
use std::sync::{LazyLock, Mutex};

static FONT_FAMILIES_BY_CODEPOINT: LazyLock<Mutex<HashMap<u32, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// An icon from a developer-supplied font pack.
pub struct Icon {
    name: &'static str,
    glyph: &'static str,
}

impl Icon {
    pub const fn new(name: &'static str, glyph: &'static str) -> Self {
        Self { name, glyph }
    }
}

pub struct IconPack {
    id: &'static str,
    icons: &'static [Icon],
    font_available: Option<bool>,
    font_family: Option<&'static str>,
}

impl IconPack {
    pub const fn new(id: &'static str, icons: &'static [Icon]) -> Self {
        Self {
            id,
            icons,
            font_available: None,
            font_family: None,
        }
    }

    /// Use this when the application already knows whether the terminal has the font.
    pub const fn with_font(mut self, available: bool) -> Self {
        self.font_available = Some(available);
        self
    }

    /// Allows foot to discover the installed pack through Fontconfig.
    pub const fn with_font_family(mut self, family: &'static str) -> Self {
        self.font_family = Some(family);
        self
    }

    /// Returns the glyph when the pack is available, or an empty string.
    pub fn resolve(&self, name: &str) -> Result<&'static str, UnknownIcon> {
        let icon = self
            .icons
            .iter()
            .find(|icon| icon.name == name)
            .ok_or_else(|| UnknownIcon {
                pack: self.id,
                name: name.to_owned(),
            })?;
        let available = self.font_available.unwrap_or_else(|| {
            std::env::var("VEXEL_ICON_PACKS")
                .is_ok_and(|packs| packs.split(',').any(|id| id == self.id))
                || self
                    .font_family
                    .is_some_and(|family| foot_has_glyph(family, icon.glyph))
        });
        Ok(if available { icon.glyph } else { "" })
    }
}

fn foot_has_glyph(family: &str, glyph: &str) -> bool {
    if !matches!(std::env::var("TERM").as_deref(), Ok("foot" | "foot-extra")) {
        return false;
    }
    font_has_glyph(family, glyph)
}

pub(crate) fn font_has_glyph(family: &str, glyph: &str) -> bool {
    let mut chars = glyph.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return false;
    };
    let codepoint = u32::from(ch);
    let Ok(mut cache) = FONT_FAMILIES_BY_CODEPOINT.lock() else {
        return false;
    };
    let families = cache.entry(codepoint).or_insert_with(|| {
        Command::new("fc-list")
            .args([
                "--format",
                "%{family}\n",
                &format!(":charset={codepoint:x}"),
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .unwrap_or_default()
    });
    families
        .split([',', '\n'])
        .any(|candidate| candidate == family)
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownIcon {
    pub pack: &'static str,
    pub name: String,
}

impl fmt::Display for UnknownIcon {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown icon {:?} in pack {:?}",
            self.name, self.pack
        )
    }
}

impl std::error::Error for UnknownIcon {}
