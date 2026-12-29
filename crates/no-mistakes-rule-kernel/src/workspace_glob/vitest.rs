use super::{expand_brace_ranges, extglob::ExtGlobPattern};
use crate::paths::{literal_path_glob, normalize_glob, runner_glob};
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::sync::Arc;

/// Vitest groups bare parentheses. Workspace patterns keep them literal.
#[derive(Clone)]
pub struct VitestGlobSet {
    plain: GlobSet,
    grouped: Arc<[ExtGlobPattern]>,
}

impl VitestGlobSet {
    pub fn build(patterns: &[String]) -> Result<Self> {
        let mut plain = GlobSetBuilder::new();
        let mut grouped = Vec::new();
        for raw in patterns {
            let pattern = expand_brace_ranges(&normalize_glob(raw));
            if pattern.contains(['(', ')']) {
                grouped.push(ExtGlobPattern::vitest(&pattern)?);
                // Picomatch also accepts an exact string before evaluating its groups.
                plain.add(runner_glob(&literal_path_glob(&pattern))?);
            } else {
                plain.add(
                    GlobBuilder::new(&pattern)
                        .backslash_escape(true)
                        .literal_separator(true)
                        .build()?,
                );
            }
        }
        Ok(Self {
            plain: plain.build()?,
            grouped: grouped.into(),
        })
    }

    pub fn is_match(&self, path: &str) -> bool {
        self.plain.is_match(path) || self.grouped.iter().any(|group| group.is_match(path))
    }
}

/// Use one repetition and the first branch of each positive group. The
/// caller checks the candidate against the project's includes and excludes.
pub fn grouped_witness(pattern: &str) -> Result<String> {
    use super::extglob_parse::{parse_segments, Segment};
    let mut parts = Vec::new();
    for segment in parse_segments(&expand_brace_ranges(pattern), true)? {
        match segment {
            Segment::DoubleStar => parts.push("__no_mistakes_witness__/nested".to_owned()),
            Segment::Atoms(atoms) => {
                let mut part = String::new();
                append_example(&atoms, &mut part);
                parts.push(part);
            }
        }
    }
    Ok(parts.join("/"))
}

fn append_example(atoms: &[super::extglob_parse::Atom], out: &mut String) {
    use super::extglob_parse::{Atom, ExtKind};
    for atom in atoms {
        match atom {
            Atom::Literal(ch) => out.push(*ch),
            Atom::AnyChar => out.push('x'),
            Atom::Star
            | Atom::Ext {
                kind: ExtKind::Not | ExtKind::NotPrefix,
                ..
            } => out.push_str("__no_mistakes_witness__"),
            Atom::Brace(alts) | Atom::Ext { alts, .. } => append_example(&alts[0], out),
            Atom::Class(class) => out.push(
                ('!'..='~')
                    .find(|&c| c != '/' && class.matches(c))
                    .unwrap_or('x'),
            ),
        }
    }
}
