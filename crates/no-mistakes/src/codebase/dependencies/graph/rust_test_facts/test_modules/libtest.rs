use super::super::syntax::Parsed;
use super::{RustTestModuleTarget, TargetWalkOut};

use crate::fx::FxHashSet;
use std::path::Path;

struct Candidate<'a> {
    file: &'a Path,
    target: RustTestModuleTarget,
    names: &'a [String],
    prefix: String,
}

// libtest matches substrings. A nested module can also match the selector
// for a top-level sibling. Scope collisions to this one compiler target.
#[derive(Default)]
pub(super) struct Filters<'a> {
    nested: FxHashSet<String>,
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

    fn record(&mut self, mut path: &str) {
        while let Some((_, suffix)) = path.split_once("::") {
            self.nested.insert(suffix.to_owned());
            path = suffix;
        }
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
            candidate.select_filter(&self.nested, &self.uncertain);
            out.test_module_targets
                .entry(candidate.file.to_path_buf())
                .or_default()
                .push(candidate.target);
        }
    }
}

impl Candidate<'_> {
    fn select_filter(&mut self, nested: &FxHashSet<String>, uncertain: &FxHashSet<String>) {
        let Some(path) = self
            .target
            .module_path
            .as_mut()
            .filter(|path| nested.contains(*path))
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
