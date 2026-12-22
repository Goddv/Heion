//! What the window is built from.
//!
//! A base is a grey, one for light and one for dark, and whether any of the
//! accent goes into it. The whole palette is stepped away from it, so the
//! surfaces, the hovers and the borders follow what was chosen here.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Base {
    /// Plain light and plain dark, with none of the accent.
    Basic,
    /// The same grey with some of the accent in it, as Heion has always been.
    #[default]
    Neutral,
    /// Lighter by day and deeper at night, for more contrast.
    Crisp,
}

impl Base {
    /// In the order they are offered.
    pub const ALL: [Base; 3] = [Base::Basic, Base::Neutral, Base::Crisp];

    /// The message its name is under.
    pub fn name(self) -> &'static str {
        match self {
            Base::Basic => "base-basic",
            Base::Neutral => "base-neutral",
            Base::Crisp => "base-crisp",
        }
    }

    /// The grey the palette is built up from.
    pub(crate) fn colour(self, dark: bool) -> [u8; 3] {
        match (self, dark) {
            (Base::Basic | Base::Neutral, false) => [235, 235, 235],
            (Base::Basic | Base::Neutral, true) => [27, 27, 27],
            (Base::Crisp, false) => [244, 244, 245],
            (Base::Crisp, true) => [20, 20, 21],
        }
    }

    /// Whether the chrome takes any of the accent.
    pub(crate) fn is_tinted(self) -> bool {
        self != Base::Basic
    }
}

/// Read a base, or the pair of colours settings kept before there were bases.
/// Only one of those pairs is still a base of its own; the rest, and anything
/// else, open on the default.
pub(crate) fn saved<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Base, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Base(Base),
        Colours { light: [u8; 3], dark: [u8; 3] },
        Unknown(serde::de::IgnoredAny),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Base(base) => base,
        Saved::Colours { light, dark }
            if light == Base::Crisp.colour(false) && dark == Base::Crisp.colour(true) =>
        {
            Base::Crisp
        },
        Saved::Colours { .. } | Saved::Unknown(_) => Base::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_choices_open_on_a_base_there_still_is() {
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
        for base in Base::ALL {
            assert_eq!(read(&serde_json::to_string(&base).unwrap()), base);
        }
        assert_eq!(
            read(r#"{"light":[244,244,245],"dark":[20,20,21]}"#),
            Base::Crisp
        );
        for other in [
            r#"{"light":[235,235,235],"dark":[27,27,27]}"#,
            r#"{"light":[238,235,229],"dark":[30,28,26]}"#,
            r#"{"kind":"Paper","texture":0.5}"#,
            r#""Graphite""#,
        ] {
            assert_eq!(read(other), Base::Neutral, "{other}");
        }
    }
}
