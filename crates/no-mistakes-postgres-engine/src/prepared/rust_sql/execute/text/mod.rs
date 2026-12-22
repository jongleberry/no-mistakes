//! SQL text composition and identifier-fragment provenance for Rust SQLx.
use super::scope::Handle;
use std::collections::BTreeMap;
use syn::Expr;

mod analyze;
mod format;
mod render;

pub(super) use analyze::{composition, expression};
pub(super) use render::render;

#[derive(Clone, PartialEq, Eq, Default)]
pub(super) struct Text {
    parts: Vec<Part>,
}

#[derive(Clone, PartialEq, Eq)]
enum Part {
    Literal(String),
    Hole(Source),
    Bind(Option<String>),
}

#[derive(Clone, PartialEq, Eq)]
enum Source {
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

impl Text {
    pub(super) fn literal(value: &str) -> Self {
        Self {
            parts: vec![Part::Literal(value.to_string())],
        }
    }

    pub(super) fn unknown() -> Self {
        Self {
            parts: vec![Part::Hole(Source::Unknown)],
        }
    }

    pub(super) fn append(&mut self, other: Self) {
        self.parts.extend(other.parts);
    }

    pub(super) fn push_bind(&mut self, identity: Option<String>) {
        self.parts.push(Part::Bind(identity));
    }

    pub(super) fn bind_identities(&self) -> Vec<Option<String>> {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Bind(identity) => Some(identity.clone()),
                _ => None,
            })
            .collect()
    }

    pub(super) fn instantiate(
        &self,
        scopes: &[BTreeMap<String, Handle>],
        args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>,
    ) -> Self {
        let mut out = Self::default();
        for part in &self.parts {
            match part {
                Part::Literal(literal) => out.parts.push(Part::Literal(literal.clone())),
                Part::Bind(identity) => out.parts.push(Part::Bind(identity.clone())),
                Part::Hole(Source::Parameter {
                    index,
                    bounded: false,
                    ..
                }) => {
                    let replacement = args
                        .iter()
                        .nth(*index)
                        .map(|arg| expression(scopes, arg))
                        .unwrap_or_else(Self::unknown);
                    out.append(replacement);
                }
                Part::Hole(source) => out.parts.push(Part::Hole(source.clone())),
            }
        }
        out
    }
}

/// Merge two branch compositions. Only the same literal shape keeps fragment
/// provenance; otherwise the joined value is opaque rather than inventing SQL.
pub(super) fn merge(left: &Text, right: &Text) -> Text {
    if left == right {
        return left.clone();
    }
    if left.parts.len() != right.parts.len() {
        return Text::unknown();
    }
    let mut out = Text::default();
    for (before, after) in left.parts.iter().zip(&right.parts) {
        match (before, after) {
            (Part::Literal(left), Part::Literal(right)) if left == right => {
                out.parts.push(Part::Literal(left.clone()));
            }
            (Part::Bind(left), Part::Bind(right)) if left == right => {
                out.parts.push(Part::Bind(left.clone()));
            }
            (Part::Hole(left), Part::Hole(right)) => {
                out.parts.push(Part::Hole(merge_source(left, right)));
            }
            _ => return Text::unknown(),
        }
    }
    out
}

fn merge_source(left: &Source, right: &Source) -> Source {
    if left == right {
        return left.clone();
    }
    // A definitely unbounded branch stays visible even when the other branch is
    // opaque. Two different unbounded producers need only one named target for
    // the finding; the opaque/unknown cases never manufacture provenance.
    for source in [left, right] {
        if matches!(
            source,
            Source::Parameter { .. } | Source::Environment { .. }
        ) {
            return source.clone();
        }
    }
    Source::Unknown
}
