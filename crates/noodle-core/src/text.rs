//! Text in English and Arabic.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Ar,
}

impl Lang {
    pub fn dir(self) -> &'static str {
        match self {
            Lang::En => "ltr",
            Lang::Ar => "rtl",
        }
    }
}

/// Text in both languages. In JSON it is either one string, used for both, or `{"en": "...", "ar": "..."}`
/// where a missing language falls back to the other.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "RawText")]
pub struct Text {
    pub en: String,
    pub ar: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawText {
    One(String),
    Both {
        #[serde(default)]
        en: String,
        #[serde(default)]
        ar: String,
    },
}

impl From<RawText> for Text {
    fn from(raw: RawText) -> Self {
        let (en, ar) = match raw {
            RawText::One(text) => (text.clone(), text),
            RawText::Both { en, ar } => (en, ar),
        };
        let (en, ar) = (en.trim().to_string(), ar.trim().to_string());
        match (en.is_empty(), ar.is_empty()) {
            (true, false) => Text { en: ar.clone(), ar },
            (false, true) => Text { ar: en.clone(), en },
            _ => Text { en, ar },
        }
    }
}

impl Text {
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Ar => &self.ar,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.en.is_empty()
    }

    /// Length of the longer language, in characters.
    pub fn len(&self) -> usize {
        self.en.chars().count().max(self.ar.chars().count())
    }
}

/// A list of lines in both languages, with the same JSON forms and fallback as [`Text`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "RawLines")]
pub struct Lines {
    pub en: Vec<String>,
    pub ar: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawLines {
    One(Vec<String>),
    Both {
        #[serde(default)]
        en: Vec<String>,
        #[serde(default)]
        ar: Vec<String>,
    },
}

impl From<RawLines> for Lines {
    fn from(raw: RawLines) -> Self {
        match raw {
            RawLines::One(lines) => Lines { en: lines.clone(), ar: lines },
            RawLines::Both { en, ar } if en.is_empty() => Lines { en: ar.clone(), ar },
            RawLines::Both { en, ar } if ar.is_empty() => Lines { ar: en.clone(), en },
            RawLines::Both { en, ar } => Lines { en, ar },
        }
    }
}

impl Lines {
    pub fn get(&self, lang: Lang) -> &[String] {
        match lang {
            Lang::En => &self.en,
            Lang::Ar => &self.ar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_language_fills_the_other() {
        let one: Text = serde_json::from_str(r#""Hold""#).unwrap();
        assert_eq!((one.get(Lang::En), one.get(Lang::Ar)), ("Hold", "Hold"));
        let ar: Text = serde_json::from_str(r#"{"ar":"اثبت"}"#).unwrap();
        assert_eq!(ar.get(Lang::En), "اثبت");
        let both: Text = serde_json::from_str(r#"{"en":"Hold","ar":"اثبت"}"#).unwrap();
        assert_eq!(both.get(Lang::Ar), "اثبت");
        let lines: Lines = serde_json::from_str(r#"{"en":["a","b"]}"#).unwrap();
        assert_eq!(lines.get(Lang::Ar), ["a", "b"]);
    }
}
