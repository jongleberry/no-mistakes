use super::super::syntax::Parsed;
use super::{RustTestModuleTarget, TargetWalkOut};

use crate::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};
use std::path::Path;

struct Candidate<'a> {
    file: &'a Path,
    target: RustTestModuleTarget,
    names: &'a [String],
    inline: &'a [(Vec<String>, String)],
    inherited: Vec<String>,
    prefix: String,
}

// Libtest matches module filters anywhere in a test name. Index reversed
// paths for suffix lookups, including matches that start inside a segment.
#[derive(Default)]
pub(super) struct Filters<'a> {
    reversed_paths: BTreeSet<String>,
    uncertain: FxHashSet<String>,
    /// Paths of the files that may hold a test themselves.
    with_tests: BTreeSet<String>,
    gates: BTreeMap<String, Vec<Vec<String>>>,
    pending: Vec<Candidate<'a>>,
}

impl<'a> Filters<'a> {
    pub(super) fn observe(&mut self, path: &[String], parsed: Option<&Parsed>) {
        let own = path.join("::");
        self.record(&own);
        if parsed.is_none_or(|parsed| parsed.may_hold_tests) {
            self.with_tests.insert(own);
        }
        if let Some(parsed) = parsed {
            for (scope, feature) in &parsed.feature_modules {
                let prefix = path
                    .iter()
                    .chain(scope)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("::");
                self.gates.entry(prefix).or_default().push(feature.clone());
            }
            for module in &parsed.modules {
                let prefix = path
                    .iter()
                    .chain(&module.scope)
                    .chain([&module.name])
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("::");
                self.gates
                    .entry(prefix)
                    .or_default()
                    .push(module.features.clone());
            }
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
        inherited: Vec<String>,
    ) {
        let names = parsed
            .and_then(|p| p.test_names.as_deref())
            .unwrap_or_default();
        self.pending.push(Candidate {
            file,
            target,
            names,
            inline: parsed.map_or(&[], |p| &p.inline_modules),
            inherited,
            prefix: path.join("::"),
        });
    }

    pub(super) fn finish(mut self, out: &mut TargetWalkOut<'_>, meta: &super::RustPackageMeta) {
        self.gates
            .retain(|_, declarations| declarations.iter().any(|gates| !gates.is_empty()));
        let mut whole_target = None;
        for mut candidate in self.pending {
            if !candidate.apply_gates(&self.gates, meta, out, &mut whole_target) {
                continue;
            }
            candidate.target.features.sort();
            candidate.target.features.dedup();
            candidate.select_filter(&self.reversed_paths, &self.uncertain);
            candidate.target.holds_tests = holds_tests(&candidate.prefix, &self.with_tests);
            out.test_module_targets
                .entry(candidate.file.to_path_buf())
                .or_default()
                .push(candidate.target);
        }
    }
}

impl Candidate<'_> {
    fn select_filter(&mut self, reversed_paths: &BTreeSet<String>, uncertain: &FxHashSet<String>) {
        let Some(path) = self.target.module_path.as_mut() else {
            return;
        };
        // Rustc normalizes Unicode identifiers. A source-spelled module
        // path can miss every test even when used as a substring.
        if !path.is_ascii() {
            self.target.module_path = None;
            return;
        }
        if !collides(path, reversed_paths) {
            return;
        }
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
        if self.names.iter().any(|name| !name.is_ascii()) {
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

fn holds_tests(path: &str, with_tests: &BTreeSet<String>) -> bool {
    let below = format!("{path}::");
    path.is_empty() && !with_tests.is_empty()
        || with_tests.contains(path)
        || with_tests
            .range::<str, _>((Excluded(below.as_str()), Unbounded))
            .next()
            .is_some_and(|other| other.starts_with(&below))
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

mod gates;
