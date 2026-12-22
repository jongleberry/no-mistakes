//! SQL text composition and identifier-fragment provenance for Rust SQLx.
use super::scope::Handle;

mod analyze;
mod format;
mod instantiate;
mod literals;
mod render;

pub(super) use analyze::{composition, expression};
pub(super) use render::render;

/// At most this many alternative compositions are kept per local. Further
/// disagreement marks the text overflowed. An execution of it is recorded as
/// incomplete when any composition, kept or dropped, holds an unbounded origin.
pub(super) const ALTERNATIVE_LIMIT: usize = 8;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Text {
    /// Branch alternatives, each one a full composition. Almost always one.
    alternatives: Vec<Vec<Part>>,
    /// More alternatives existed than the limit; checking this text is incomplete.
    overflowed: bool,
    /// Some composition, kept or dropped, holds an unbounded origin.
    unbounded: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Part {
    Literal(String),
    Hole(Source),
    Bind(Option<String>),
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Source {
    Unknown,
    Parameter {
        index: usize,
        name: String,
        bounded: bool,
    },
    Environment {
        key: Option<String>,
    },
}

impl Source {
    fn unbounded(&self) -> bool {
        matches!(
            self,
            Self::Parameter { bounded: false, .. } | Self::Environment { .. }
        )
    }
}

/// The one place a handle is read as text. Tracked text keeps its composition
/// and identity; a parameter becomes text with one parameter hole and keeps
/// its binding id, so a copy of it is the same value for row-key identity.
/// Anything else is not text.
pub(super) fn handle_text(handle: &Handle) -> Option<(Option<u32>, Text)> {
    match handle {
        Handle::Text { id, text } => Some((*id, text.clone())),
        Handle::Input {
            id,
            index,
            name,
            ty,
        } => Some((
            Some(*id),
            Text::from_parts(vec![Part::Hole(Source::Parameter {
                index: *index,
                name: name.clone(),
                bounded: ty.bounded(),
            })]),
        )),
        _ => None,
    }
}

impl Default for Text {
    fn default() -> Self {
        Self {
            alternatives: vec![Vec::new()],
            overflowed: false,
            unbounded: false,
        }
    }
}

impl Text {
    pub(super) fn literal(value: &str) -> Self {
        Self::from_parts(vec![Part::Literal(value.to_string())])
    }

    pub(super) fn unknown() -> Self {
        Self::from_parts(vec![Part::Hole(Source::Unknown)])
    }

    pub(super) fn from_parts(parts: Vec<Part>) -> Self {
        Self {
            unbounded: parts
                .iter()
                .any(|part| matches!(part, Part::Hole(source) if source.unbounded())),
            alternatives: vec![parts],
            overflowed: false,
        }
    }

    pub(super) fn alternatives(&self) -> &[Vec<Part>] {
        &self.alternatives
    }

    /// Compositions were dropped and an unbounded origin may be among them.
    pub(super) fn may_hide_origin(&self) -> bool {
        self.overflowed && self.unbounded
    }

    /// Cartesian append: each of this text's alternatives gains each of the
    /// other's, capped at the alternative limit.
    pub(super) fn append(&mut self, other: Self) {
        let mut out = Vec::new();
        let mut overflowed = self.overflowed || other.overflowed;
        'outer: for before in &self.alternatives {
            for after in &other.alternatives {
                if out.len() >= ALTERNATIVE_LIMIT {
                    overflowed = true;
                    break 'outer;
                }
                let mut parts = before.clone();
                parts.extend(after.iter().cloned());
                out.push(parts);
            }
        }
        self.alternatives = out;
        self.overflowed = overflowed;
        self.unbounded |= other.unbounded;
    }

    /// Branch union: alternatives from both sides, deduplicated, capped.
    pub(super) fn union(&mut self, other: &Self) {
        let mut overflowed = self.overflowed || other.overflowed;
        for alternative in &other.alternatives {
            if self.alternatives.contains(alternative) {
                continue;
            }
            if self.alternatives.len() >= ALTERNATIVE_LIMIT {
                overflowed = true;
                break;
            }
            self.alternatives.push(alternative.clone());
        }
        self.overflowed = overflowed;
        self.unbounded |= other.unbounded;
    }

    pub(super) fn push_bind(&mut self, identity: Option<String>) {
        for alternative in &mut self.alternatives {
            alternative.push(Part::Bind(identity.clone()));
        }
    }

    /// Bind identities in order. A position keeps its identity only when
    /// every alternative agrees on it; disagreement or a missing position
    /// conservatively reads as unknown rather than inventing a match.
    pub(super) fn bind_identities(&self) -> Vec<Option<String>> {
        let collect = |parts: &[Part]| {
            parts
                .iter()
                .filter_map(|part| match part {
                    Part::Bind(identity) => Some(identity.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut out = collect(&self.alternatives[0]);
        for alternative in &self.alternatives[1..] {
            let other = collect(alternative);
            let len = out.len().max(other.len());
            out.resize(len, None);
            for index in 0..len {
                if other.get(index) != out.get(index) {
                    out[index] = None;
                }
            }
        }
        out
    }
}
