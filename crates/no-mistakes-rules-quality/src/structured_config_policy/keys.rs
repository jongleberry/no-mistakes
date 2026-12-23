//! The two ways an option names a key: a dotted string, or a list of literal
//! keys (`keyPath`) for names that contain `.`.

use super::{value_at_key, ValueAssertion};
use serde_yaml::Value;

#[derive(Clone, Copy)]
pub(crate) enum Selector<'a> {
    Dotted(&'a str),
    Literal(&'a [String]),
}

pub(crate) enum Part<'a> {
    Each,
    Index(usize),
    Name(&'a str),
}

impl<'a> Selector<'a> {
    fn new(dotted: &'a str, literal: Option<&'a [String]>) -> Option<Self> {
        if let Some(literal) = literal.filter(|keys| !keys.is_empty()) {
            Some(Self::Literal(literal))
        } else {
            (!dotted.is_empty()).then_some(Self::Dotted(dotted))
        }
    }

    pub(crate) fn parts(self) -> Vec<Part<'a>> {
        match self {
            Self::Dotted(dotted) => dotted
                .split('.')
                .filter(|part| !part.is_empty())
                .map(|part| match part {
                    "[]" => Part::Each,
                    _ => part.parse().map_or(Part::Name(part), Part::Index),
                })
                .collect(),
            Self::Literal(keys) => keys.iter().map(|key| Part::Name(key)).collect(),
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::Dotted(dotted) => dotted.to_string(),
            Self::Literal(keys) => format!("{keys:?}"),
        }
    }
}

impl ValueAssertion {
    pub(crate) fn selector(&self) -> Option<Selector<'_>> {
        Selector::new(&self.key, self.key_path.as_deref())
    }

    /// The selector read from the `equals-file` comparison file.
    pub(crate) fn comparison_selector(&self) -> Option<Selector<'_>> {
        Selector::new(&self.from_key, self.from_key_path.as_deref()).or_else(|| self.selector())
    }
}

/// A dotted name with an empty segment (`./a`, `.`, `a..b`) is not a usable
/// path, so it can also be read as one literal key.
pub(crate) fn has_empty_segment(dotted: &str) -> bool {
    dotted.split('.').any(str::is_empty)
}

pub(crate) fn literal_value<'a>(value: &'a Value, keys: &[String]) -> Option<&'a Value> {
    keys.iter()
        .try_fold(value, |current, key| current.get(key.as_str()))
}

/// Lookup for a key list option: the dotted path first, so every path that
/// resolves keeps its result, then the literal key if the name has an empty
/// segment.
pub(crate) fn listed_value<'a>(value: &'a Value, dotted: &str) -> Option<&'a Value> {
    value_at_key(value, dotted).or_else(|| {
        has_empty_segment(dotted)
            .then(|| value.get(dotted))
            .flatten()
    })
}
