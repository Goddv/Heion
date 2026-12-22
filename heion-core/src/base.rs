//! What the window is built from.
//!
//! A base is a material with a colour of its own in light and in dark. Some
//! have a texture as well: the grain of sand, the ribs of laid paper, the
//! marks a brush leaves in graphite. The palette is built up from the colour,
//! so the surfaces, the hovers and the borders all lean the way the base does;
//! the texture is drawn over the window by `grain.rs`.

use egui::Color32;
use serde::{Deserialize, Serialize};

use crate::theme::mix;

/// Which material the window is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Plain grey, as Heion has always been.
    #[default]
    Normal,
    Graphite,
    Paper,
    Sand,
    /// The plain grey with some of the accent in it.
    Tinted,
}

impl Kind {
    /// In the order they are offered.
    pub const ALL: [Kind; 5] = [
        Kind::Normal,
        Kind::Graphite,
        Kind::Paper,
        Kind::Sand,
        Kind::Tinted,
    ];

    /// The message its name is under.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Normal => "base-normal",
            Kind::Graphite => "base-graphite",
            Kind::Paper => "base-paper",
            Kind::Sand => "base-sand",
            Kind::Tinted => "base-tinted",
        }
    }
}

/// Which grey [`Kind::Normal`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shade {
    #[default]
    Neutral,
    /// Lighter by day and deeper at night, for more contrast.
    Crisp,
}

/// How [`Kind::Graphite`] is finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finish {
    #[default]
    Matte,
    Brushed,
    Pencil,
}

/// Which sheet [`Kind::Paper`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sheet {
    Smooth,
    /// With the ribs a paper mould leaves.
    Laid,
    /// Cold-pressed, as for watercolour.
    #[default]
    Cotton,
}

/// How big the grains of [`Kind::Sand`] are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grain {
    Fine,
    #[default]
    Medium,
    Coarse,
}

/// How much of the accent [`Kind::Tinted`] takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tint {
    Soft,
    #[default]
    Medium,
    Deep,
}

/// A texture, for the bases that have one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Texture {
    Matte,
    Brushed,
    Pencil,
    Smooth,
    Laid,
    Cotton,
    FineSand,
    MediumSand,
    CoarseSand,
}

/// The base, with what was chosen for every kind of it, so that going from
/// one to another and back finds each as it was left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Base {
    pub kind: Kind,
    pub shade: Shade,
    pub finish: Finish,
    pub sheet: Sheet,
    pub grain: Grain,
    pub tint: Tint,
    /// How strongly the texture shows, from 0 to 1.
    pub texture: f32,
    /// Whether graphite, paper and sand take some of the accent too, as much
    /// of it as [`Base::tint`] says.
    pub tinted: bool,
}

impl Default for Base {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// The options of one kind of base: the message they are under, theirs, and
/// which is chosen.
pub struct Options {
    pub label: &'static str,
    pub names: &'static [&'static str],
    pub chosen: usize,
}

impl Base {
    pub const NORMAL: Base = Base {
        kind: Kind::Normal,
        shade: Shade::Neutral,
        finish: Finish::Matte,
        sheet: Sheet::Cotton,
        grain: Grain::Medium,
        tint: Tint::Medium,
        texture: 0.5,
        tinted: false,
    };
    pub const CRISP: Base = Base {
        shade: Shade::Crisp,
        ..Base::NORMAL
    };

    pub const fn of(kind: Kind) -> Base {
        Base {
            kind,
            ..Base::NORMAL
        }
    }

    /// The colour the palette is built up from.
    pub fn colour(self, dark: bool, accent: Color32) -> [u8; 3] {
        let pick = |light: [u8; 3], night: [u8; 3]| if dark { night } else { light };
        let own = match (self.kind, self.shade) {
            (Kind::Normal, Shade::Crisp) => pick([244, 244, 245], [20, 20, 21]),
            (Kind::Normal | Kind::Tinted, _) => pick([235, 235, 235], [27, 27, 27]),
            // Pencil lead: a cool grey, a step darker than the plain one.
            (Kind::Graphite, _) => pick([221, 223, 227], [25, 26, 29]),
            (Kind::Paper, _) => pick([246, 242, 232], [35, 32, 27]),
            (Kind::Sand, _) => pick([238, 227, 206], [41, 35, 26]),
        };
        if !self.is_tinted() {
            return own;
        }
        let by = match (self.tint, dark) {
            (Tint::Soft, false) => 0.06,
            (Tint::Soft, true) => 0.07,
            (Tint::Medium, false) => 0.12,
            (Tint::Medium, true) => 0.13,
            (Tint::Deep, false) => 0.20,
            (Tint::Deep, true) => 0.21,
        };
        let tinted = mix(Color32::from_rgb(own[0], own[1], own[2]), accent, by);
        [tinted.r(), tinted.g(), tinted.b()]
    }

    /// Whether some of the accent is in it: always in the base that is named
    /// for it, and in a material when the reader asked for that.
    pub fn is_tinted(self) -> bool {
        self.kind == Kind::Tinted || (self.tinted && self.texture().is_some())
    }

    /// What the texture is dyed with.
    pub fn dye(self, accent: Color32) -> Color32 {
        if self.is_tinted() {
            mix(Color32::WHITE, accent, 0.45)
        } else {
            Color32::WHITE
        }
    }

    /// How much of the accent that is mixed into the window reaches it. The
    /// greys take all of it. Paper and sand would turn green under a blue one,
    /// and stop looking like what they are, so a material keeps its own colour.
    pub(crate) fn takes_accent(self) -> f32 {
        if self.kind == Kind::Normal || self.is_tinted() {
            1.0
        } else {
            0.0
        }
    }

    pub fn texture(self) -> Option<Texture> {
        match self.kind {
            Kind::Normal | Kind::Tinted => None,
            Kind::Graphite => Some(match self.finish {
                Finish::Matte => Texture::Matte,
                Finish::Brushed => Texture::Brushed,
                Finish::Pencil => Texture::Pencil,
            }),
            Kind::Paper => Some(match self.sheet {
                Sheet::Smooth => Texture::Smooth,
                Sheet::Laid => Texture::Laid,
                Sheet::Cotton => Texture::Cotton,
            }),
            Kind::Sand => Some(match self.grain {
                Grain::Fine => Texture::FineSand,
                Grain::Medium => Texture::MediumSand,
                Grain::Coarse => Texture::CoarseSand,
            }),
        }
    }

    /// What there is to choose about this kind of base.
    pub fn options(self) -> Options {
        let (label, names, chosen): (_, &'static [&'static str], _) = match self.kind {
            Kind::Normal => (
                "base-shade",
                &["base-neutral", "base-crisp"],
                self.shade as usize,
            ),
            Kind::Graphite => (
                "base-finish",
                &["base-matte", "base-brushed", "base-pencil"],
                self.finish as usize,
            ),
            Kind::Paper => (
                "base-sheet",
                &["base-smooth", "base-laid", "base-cotton"],
                self.sheet as usize,
            ),
            Kind::Sand => (
                "base-grain",
                &["base-fine", "base-medium", "base-coarse"],
                self.grain as usize,
            ),
            Kind::Tinted => (
                "base-tint",
                &["base-tint-soft", "base-tint-medium", "base-tint-deep"],
                self.tint as usize,
            ),
        };
        Options {
            label,
            names,
            chosen,
        }
    }

    /// The same base with the option at `index` of [`Base::options`] chosen.
    #[must_use]
    pub fn choosing(mut self, index: usize) -> Base {
        match self.kind {
            Kind::Normal => self.shade = [Shade::Neutral, Shade::Crisp][index.min(1)],
            Kind::Graphite => {
                self.finish = [Finish::Matte, Finish::Brushed, Finish::Pencil][index.min(2)];
            },
            Kind::Paper => self.sheet = [Sheet::Smooth, Sheet::Laid, Sheet::Cotton][index.min(2)],
            Kind::Sand => self.grain = [Grain::Fine, Grain::Medium, Grain::Coarse][index.min(2)],
            Kind::Tinted => self.tint = [Tint::Soft, Tint::Medium, Tint::Deep][index.min(2)],
        }
        self
    }
}

/// Read a base, or the pair of colours settings kept before there were bases.
/// Each of the old colours becomes the base nearest to it; a pair that is none
/// of them was mixed from an accent.
pub(crate) fn saved<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Base, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        // First: a base has a default for everything, so it would take this.
        Colours { light: [u8; 3], dark: [u8; 3] },
        Base(Base),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Base(base) => base,
        Saved::Colours { light, dark } => match (light, dark) {
            // Neutral, sage and lavender.
            ([235, 235, 235], [27, 27, 27])
            | ([232, 237, 232], [24, 29, 26])
            | ([239, 235, 243], [28, 26, 32]) => Base::NORMAL,
            ([244, 244, 245], [20, 20, 21]) => Base::CRISP,
            // Warm and blush.
            ([238, 235, 229], [30, 28, 26]) | ([242, 234, 236], [31, 25, 27]) => {
                Base::of(Kind::Paper)
            },
            // Cool and midnight.
            ([232, 236, 242], [24, 27, 32]) | ([231, 234, 244], [15, 18, 30]) => {
                Base::of(Kind::Graphite)
            },
            _ => Base::of(Kind::Tinted),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_can_be_chosen_and_is_kept() {
        let mut base = Base::NORMAL;
        for kind in Kind::ALL {
            base.kind = kind;
            for index in 0..base.options().names.len() {
                base = base.choosing(index);
                assert_eq!(base.options().chosen, index, "{kind:?}");
            }
        }
        // Going round them all has left each at its last.
        base.kind = Kind::Sand;
        assert_eq!(base.texture(), Some(Texture::CoarseSand));
        base.kind = Kind::Graphite;
        assert_eq!(base.texture(), Some(Texture::Pencil));
    }

    #[test]
    fn a_material_takes_the_accent_only_when_asked() {
        let accent = Color32::from_rgb(40, 90, 240);
        for kind in [Kind::Graphite, Kind::Paper, Kind::Sand] {
            let mut base = Base::of(kind);
            for dark in [false, true] {
                let own = base.colour(dark, accent);
                assert_eq!(own, base.colour(dark, Color32::RED), "{kind:?}");
                base.tinted = true;
                let tinted = base.colour(dark, accent);
                assert!(tinted[2] > own[2] || tinted[0] < own[0], "{kind:?}");
                assert_ne!(tinted, base.colour(dark, Color32::RED), "{kind:?}");
                base.tinted = false;
            }
            assert_eq!(base.dye(accent), Color32::WHITE);
        }
        // The plain grey has a tinted base beside it instead.
        let mut plain = Base::NORMAL;
        plain.tinted = true;
        assert!(!plain.is_tinted());
    }

    #[test]
    fn the_old_colours_become_bases() {
        #[derive(Deserialize)]
        struct Holder {
            #[serde(deserialize_with = "saved")]
            base: Base,
        }
        let read = |json: &str| {
            serde_json::from_str::<Holder>(&format!(r#"{{"base":{json}}}"#))
                .unwrap()
                .base
        };
        let colours = |light: [u8; 3], dark: [u8; 3]| {
            read(&format!(r#"{{"light":{light:?},"dark":{dark:?}}}"#))
        };
        assert_eq!(colours([235; 3], [27; 3]), Base::NORMAL);
        assert_eq!(colours([244, 244, 245], [20, 20, 21]), Base::CRISP);
        assert_eq!(colours([238, 235, 229], [30, 28, 26]).kind, Kind::Paper);
        assert_eq!(colours([232, 236, 242], [24, 27, 32]).kind, Kind::Graphite);
        assert_eq!(colours([229, 226, 235], [40, 36, 46]).kind, Kind::Tinted);

        let sand = Base::of(Kind::Sand).choosing(0);
        assert_eq!(read(&serde_json::to_string(&sand).unwrap()), sand);
        assert_eq!(read(r#"{"kind":"Paper"}"#), Base::of(Kind::Paper));
    }
}
