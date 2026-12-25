use std::fmt;

/// An icon from a developer-supplied font pack.
pub struct Icon {
    name: &'static str,
    glyph: &'static str,
    fallback: &'static str,
}

impl Icon {
    pub const fn new(name: &'static str, glyph: &'static str, fallback: &'static str) -> Self {
        Self {
            name,
            glyph,
            fallback,
        }
    }
}

pub struct IconPack {
    id: &'static str,
    icons: &'static [Icon],
    font_available: Option<bool>,
}

impl IconPack {
    pub const fn new(id: &'static str, icons: &'static [Icon]) -> Self {
        Self {
            id,
            icons,
            font_available: None,
        }
    }

    /// Use this when the application already knows whether the terminal has the font.
    pub const fn with_font(mut self, available: bool) -> Self {
        self.font_available = Some(available);
        self
    }

    /// Returns the glyph in a window started with this pack, or its fallback text.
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
        });
        Ok(if available { icon.glyph } else { icon.fallback })
    }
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
