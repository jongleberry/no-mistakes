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
    pending: Vec<Candidate<'a>>,
}

impl<'a> Filters<'a> {
    pub(super) fn observe(&mut self, path: &[String], parsed: Option<&Parsed>) {
        self.record(&path.join("::"));
        if let Some(parsed) = parsed {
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
        for Candidate {
            file,
            mut target,
            names,
            prefix,
        } in self.pending
        {
            if target
                .module_path
                .as_ref()
                .is_some_and(|path| self.nested.contains(path))
            {
                target.exact_tests = names
                    .iter()
                    .map(|name| {
                        if prefix.is_empty() {
                            name.clone()
                        } else {
                            format!("{prefix}::{name}")
                        }
                    })
                    .collect();
            }
            out.test_module_targets
                .entry(file.to_path_buf())
                .or_default()
                .push(target);
        }
    }
}
