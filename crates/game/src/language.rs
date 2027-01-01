//! The language of every text on the screen. The texts stand in English where they are used, and
//! a table has the others.

mod thai;

use std::{
    fmt::{Display, Write},
    sync::atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    Thai,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Thai];

    /// What it calls itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Thai => "ภาษาไทย",
        }
    }
}

/// The whole program speaks one language, so nobody has to pass it along.
static THAI: AtomicBool = AtomicBool::new(false);

/// From now on [`tr`] answers in this language.
pub fn speak(language: Language) {
    let thai = match language {
        Language::English => false,
        Language::Thai => true,
    };
    THAI.store(thai, Ordering::Relaxed);
}

pub fn spoken() -> Language {
    if THAI.load(Ordering::Relaxed) {
        Language::Thai
    } else {
        Language::English
    }
}

/// A text in the language of the player.
pub fn tr(english: &'static str) -> &'static str {
    match spoken() {
        Language::English => english,
        Language::Thai => in_thai(english).unwrap_or(english),
    }
}

fn in_thai(english: &str) -> Option<&'static str> {
    let index = thai::TEXTS.binary_search_by_key(&english, |(key, _)| key);
    index.ok().map(|index| thai::TEXTS[index].1)
}

/// Puts the values into the places marked `{}`. Use [`say`], which translates the text first.
pub fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut full = String::with_capacity(text.len() + 16);
    let mut values = values.iter();
    for (i, part) in text.split("{}").enumerate() {
        if i > 0
            && let Some(value) = values.next()
        {
            // Writing to a string cannot fail.
            let _ = write!(full, "{value}");
        }
        full.push_str(part);
    }
    full
}

/// Like `format!`, in the language of the player. Every place is a plain `{}`.
macro_rules! say {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::language::fill($crate::language::tr($text), &[$(&$value as &dyn std::fmt::Display),*])
    };
}
pub(crate) use say;

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: [&str; 8] = [
        include_str!("ui/text.rs"),
        include_str!("ui/story.rs"),
        include_str!("ui/book.rs"),
        include_str!("ui/hud.rs"),
        include_str!("ui/marks.rs"),
        include_str!("ui/menus.rs"),
        include_str!("ui/options.rs"),
        include_str!("ui/mod.rs"),
    ];

    /// What stands between the quotes at the start of `code`, as the compiler sees it.
    fn literal(code: &str) -> Option<String> {
        let mut text = String::new();
        let mut signs = code.trim_start().strip_prefix('"')?.chars();
        loop {
            match signs.next()? {
                '"' => return Some(text),
                '\\' => match signs.next()? {
                    'n' => text.push('\n'),
                    '\n' => {
                        let rest = signs.as_str().trim_start();
                        signs = rest.chars();
                    }
                    other => text.push(other),
                },
                sign => text.push(sign),
            }
        }
    }

    #[test]
    fn every_text_is_there_in_thai() {
        let mut found = 0;
        for source in SOURCES {
            let source = source.replace('\r', "");
            let code = source.split("#[cfg(test)]\nmod").next().unwrap();
            for call in ["tr(", "say!("] {
                for (at, _) in code.match_indices(call) {
                    let named = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                    if let Some(text) = literal(&code[at + call.len()..]).filter(|_| !named) {
                        assert!(in_thai(&text).is_some(), "no Thai for {text:?}");
                        found += 1;
                    }
                }
            }
        }
        assert!(found > 500, "{found}");
    }

    #[test]
    fn the_table_can_be_searched_and_fits() {
        for pair in thai::TEXTS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{:?}", pair[1].0);
        }
        for (english, thai) in thai::TEXTS {
            let places = |text: &str| text.matches("{}").count();
            assert_eq!(places(english), places(thai), "{english}");
            assert_eq!(english.matches('\n').count(), thai.matches('\n').count());
        }
    }

    #[test]
    fn values_go_where_they_belong() {
        assert_eq!(fill("{} of {}", &[&1, &"two"]), "1 of two");
        assert_eq!(say!("Marker ({})", 3), "Marker (3)");
    }
}
