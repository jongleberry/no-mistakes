use super::super::syntax::Parsed;
use super::{RustTestModuleTarget, TargetWalkOut};

use crate::fx::FxHashSet;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};
use std::path::Path;

struct Candidate<'a> {
    file: &'a Path,
    target: RustTestModuleTarget,
    names: &'a [String],
    prefix: String,
}

// Libtest matches module filters anywhere in a test name. Index reversed
// paths for suffix lookups, including matches that start inside a segment.
#[derive(Default)]
pub(super) struct Filters<'a> {
    reversed_paths: BTreeSet<String>,
    uncertain: FxHashSet<String>,
    pending: Vec<Candidate<'a>>,
}

impl<'a> Filters<'a> {
    pub(super) fn observe(&mut self, path: &[String], parsed: Option<&Parsed>) {
        self.record(&path.join("::"));
        if let Some(parsed) = parsed {
            for relative in &parsed.uncertain_modules {
                self.uncertain.insert(
                    path.iter()
                        .chain(relative)
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join("::"),
                );
            }
            for (parent, name) in &parsed.inline_modules {
                let full = path
                    .iter()
                    .chain(parent)
                    .chain([name])
                    .map(String::as_str)
                    .collect::<Vec<_>>();
                self.record(&full.join("::"));
            }
        }
    }

    fn record(&mut self, path: &str) {
        self.reversed_paths.insert(path.chars().rev().collect());
    }

    pub(super) fn push(
        &mut self,
        file: &'a Path,
        target: RustTestModuleTarget,
        parsed: Option<&'a Parsed>,
        path: &[String],
    ) {
        let names = parsed
            .and_then(|p| p.test_names.as_deref())
            .unwrap_or_default();
        self.pending.push(Candidate {
            file,
            target,
            names,
            prefix: path.join("::"),
        });
    }

    pub(super) fn finish(self, out: &mut TargetWalkOut<'_>) {
        for mut candidate in self.pending {
            candidate.select_filter(&self.reversed_paths, &self.uncertain);
            out.test_module_targets
                .entry(candidate.file.to_path_buf())
                .or_default()
                .push(candidate.target);
        }
    }
}

impl Candidate<'_> {
    fn select_filter(&mut self, reversed_paths: &BTreeSet<String>, uncertain: &FxHashSet<String>) {
        let Some(path) = self
            .target
            .module_path
            .as_mut()
            .filter(|path| collides(path, reversed_paths))
        else {
            return;
        };
        // A raw segment inside a path can break even a substring match.
        // An alternate module source can add tests outside the known child.
        if uncertain.contains(path)
            || path
                .match_indices("::")
                .any(|(i, _)| uncertain.contains(&path[..i]))
        {
            if let Some(end) = path.find("::") {
                path.truncate(end);
            }
            return;
        }
        self.target.exact_tests = self
            .names
            .iter()
            .map(|name| {
                if self.prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{}::{name}", self.prefix)
                }
            })
            .collect();
    }
}

fn collides(path: &str, reversed_paths: &BTreeSet<String>) -> bool {
    let reversed: String = path.chars().rev().collect();
    // The path itself is a match by design. A strictly longer path with this
    // suffix is an additional match followed by libtest's required `::`.
    reversed_paths
        .range::<str, _>((Excluded(reversed.as_str()), Unbounded))
        .next()
        .is_some_and(|other| other.starts_with(&reversed))
}
