// SPDX-License-Identifier: GPL-3.0-or-later
//! Player settings kept in the profile: the graphics preset (WISH-084).
//!
//! The game crate maps [`GraphicsPreset`] to its render settings; this
//! crate only names the presets, orders them and reads them from the
//! profile file. A damaged value never refuses the profile: it reads as
//! [`GraphicsPreset::High`], so money and progress are kept.

use serde::{Deserialize, Deserializer, Serialize};

/// A graphics preset, from cheapest to finest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsPreset {
    /// For weak machines.
    Low,
    /// Smooth edges, two torch shadows.
    Medium,
    /// The default.
    #[default]
    High,
    /// Everything.
    Ultra,
}

impl GraphicsPreset {
    /// All presets, cheapest first.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// The name in the profile file and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    /// The preset with this exact name, if any.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// True for the preset the game starts with when nothing is saved.
    // Serde passes the field by reference.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Reads a preset leniently: any value that is not exactly one of the
    /// names (another case, a number, null, a list) gives the default.
    ///
    /// # Errors
    /// Only when the text around the value is not JSON at all.
    pub fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(d)?;
        Ok(value.as_str().and_then(Self::from_name).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_their_names_in_order_and_high_is_the_default() {
        let names: Vec<&str> = GraphicsPreset::ALL.iter().map(|p| p.name()).collect();
        assert_eq!(names, ["low", "medium", "high", "ultra"]);
        for p in GraphicsPreset::ALL {
            assert_eq!(GraphicsPreset::from_name(p.name()), Some(p));
            assert_eq!(p.is_default(), p == GraphicsPreset::High);
        }
        assert_eq!(GraphicsPreset::default(), GraphicsPreset::High);
        assert_eq!(GraphicsPreset::from_name("High"), None);
        assert_eq!(GraphicsPreset::from_name("hoch 🔥"), None);
        assert_eq!(GraphicsPreset::from_name(""), None);
    }

    #[test]
    fn a_preset_is_written_as_its_name() {
        for p in GraphicsPreset::ALL {
            assert_eq!(
                serde_json::to_string(&p).unwrap(),
                format!("\"{}\"", p.name())
            );
        }
    }
}
