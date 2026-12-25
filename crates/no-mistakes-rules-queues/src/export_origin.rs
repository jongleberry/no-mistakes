//! One walk from an export to the file that defines it.
//!
//! The search returns that file, or the file that has no facts where the
//! specifier still resolved. Callers read a queue, a stable string, or an
//! unread file from the result. `export *` does not re-export `default`, and
//! two star exports of one name count only when they agree.

use crate::extract::FileFacts;
use crate::facts::class_fields::BOUND_DEFAULT;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The file and local binding an export names, with its canonical export.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExportOrigin {
    pub file: PathBuf,
    pub binding: String,
    pub export: String,
}

/// Where following an export stopped.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ExportEnd {
    Origin(ExportOrigin),
    /// The specifier resolved to a file this analysis did not read.
    NoFacts {
        file: PathBuf,
    },
}

/// The end of a search, plus every export name the walk saw.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FollowedExport {
    pub end: Option<ExportEnd>,
    pub seen: Vec<String>,
    pub unread: Vec<PathBuf>,
}

/// `Stable` is an enqueue string: a blocked export stops the walk, and an
/// explicit export with no value does not continue into `export *`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowKind {
    Value,
    Stable,
}

pub fn follow_export<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    export: &str,
    kind: FollowKind,
) -> FollowedExport {
    let mut walk = Walk {
        facts,
        resolver,
        remapper,
        stable: kind == FollowKind::Stable,
        active: HashSet::new(),
        memo: HashMap::new(),
        seen: BTreeSet::new(),
        unread: BTreeSet::new(),
    };
    let end = match walk.resolve(path, export).0 {
        Outcome::End(end) => Some(end),
        Outcome::Empty | Outcome::Conflict => None,
    };
    FollowedExport {
        end,
        seen: walk.seen.into_iter().collect(),
        unread: walk.unread.into_iter().collect(),
    }
}

#[derive(Clone, Eq, PartialEq)]
enum Outcome {
    Empty,
    Conflict,
    End(ExportEnd),
}

struct Walk<'a, R> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn PathRemapper,
    stable: bool,
    active: HashSet<(PathBuf, String)>,
    memo: HashMap<(PathBuf, String), Outcome>,
    seen: BTreeSet<String>,
    unread: BTreeSet<PathBuf>,
}

impl<R: ImportResolverFacade> Walk<'_, R> {
    fn resolve(&mut self, path: &Path, export: &str) -> (Outcome, bool) {
        let export = match export {
            BOUND_DEFAULT => "default",
            other => other,
        };
        self.seen.insert(export.to_string());
        let key = (path.to_path_buf(), export.to_string());
        if let Some(outcome) = self.memo.get(&key) {
            return (outcome.clone(), false);
        }
        if !self.active.insert(key.clone()) {
            return (Outcome::Empty, true);
        }
        let (outcome, hit_cycle) = self.resolve_uncached(path, export);
        self.active.remove(&key);
        if !hit_cycle {
            self.memo.insert(key, outcome.clone());
        }
        (outcome, hit_cycle)
    }

    fn resolve_uncached(&mut self, path: &Path, export: &str) -> (Outcome, bool) {
        let Some(file) = self.facts.get(path) else {
            return (
                Outcome::End(ExportEnd::NoFacts {
                    file: path.to_path_buf(),
                }),
                false,
            );
        };
        if self.stable && file.blocked_enqueue_exports.contains(export) {
            return (Outcome::Empty, false);
        }
        match decide(file, export, self.stable) {
            Step::Follow(specifier, imported) => self.follow(path, &specifier, &imported),
            Step::Origin { binding, export } => {
                let file = path.to_path_buf();
                let end = ExportEnd::Origin(ExportOrigin {
                    file,
                    binding,
                    export,
                });
                (Outcome::End(end), false)
            }
            Step::Stars(specifiers) => self.stars(path, export, &specifiers),
            Step::Done => (Outcome::Empty, false),
        }
    }

    fn follow(&mut self, path: &Path, specifier: &str, export: &str) -> (Outcome, bool) {
        self.seen.insert(export.to_string());
        let next = self
            .resolver
            .resolve(specifier, path)
            .and_then(|next| self.remapper.remap(&next));
        next.map_or((Outcome::Empty, false), |next| self.resolve(&next, export))
    }

    fn stars(&mut self, path: &Path, export: &str, specifiers: &[String]) -> (Outcome, bool) {
        let mut matched = None;
        let mut no_facts = Vec::new();
        let mut hit_cycle = false;
        for specifier in specifiers {
            let (outcome, branch_cycle) = self.follow(path, specifier, export);
            hit_cycle |= branch_cycle;
            match outcome {
                Outcome::Empty => {}
                Outcome::Conflict => return (Outcome::Conflict, hit_cycle),
                Outcome::End(ExportEnd::NoFacts { file }) => no_facts.push(file),
                Outcome::End(ExportEnd::Origin(origin)) => {
                    if matched.as_ref().is_some_and(|previous| previous != &origin) {
                        return (Outcome::Conflict, hit_cycle);
                    }
                    matched = Some(origin);
                }
            }
        }
        if let Some(origin) = matched {
            let end = ExportEnd::Origin(origin);
            let outcome = if no_facts.is_empty() {
                Outcome::End(end)
            } else {
                Outcome::Conflict
            };
            return (outcome, hit_cycle);
        }
        let Some(first) = no_facts.first().cloned() else {
            return (Outcome::Empty, hit_cycle);
        };
        self.unread.extend(no_facts);
        (Outcome::End(ExportEnd::NoFacts { file: first }), hit_cycle)
    }
}

#[path = "export_origin_decide.rs"]
mod decide;
use decide::{decide, Step};

#[cfg(test)]
#[path = "export_origin_tests.rs"]
mod tests;
