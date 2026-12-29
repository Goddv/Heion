//! Whether window surfaces, hovers and borders take a tint from the accent.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Base {
    /// Plain light and plain dark, with none of the accent.
    Basic,
    /// The same grey with some of the accent in it.
    #[default]
    #[serde(alias = "Crisp")]
    Neutral,
}

impl Base {
    /// In the order they are offered.
    pub const ALL: [Base; 2] = [Base::Basic, Base::Neutral];

    /// The message its name is under.
    pub fn name(self) -> &'static str {
        match self {
            Base::Basic => "base-basic",
            Base::Neutral => "base-neutral",
        }
    }

    /// Whether the chrome takes any of the accent.
    pub(crate) fn is_tinted(self) -> bool {
        self == Base::Neutral
    }
}

/// Legacy light/dark colour pairs and unknown choices use the default base.
pub(crate) fn saved<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Base, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Base(Base),
        Unknown(serde::de::IgnoredAny),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Base(base) => base,
        Saved::Unknown(_) => Base::default(),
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
        for other in [
            r#""Crisp""#,
            r#"{"light":[244,244,245],"dark":[20,20,21]}"#,
            r#"{"light":[235,235,235],"dark":[27,27,27]}"#,
            r#"{"light":[238,235,229],"dark":[30,28,26]}"#,
            r#"{"kind":"Paper","texture":0.5}"#,
            r#""Graphite""#,
        ] {
            assert_eq!(read(other), Base::Neutral, "{other}");
        }
    }
}
