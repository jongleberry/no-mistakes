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
        visited: HashSet::new(),
        seen: BTreeSet::new(),
        unread: BTreeSet::new(),
    };
    let end = walk.resolve(path, export);
    FollowedExport {
        end,
        seen: walk.seen.into_iter().collect(),
        unread: walk.unread.into_iter().collect(),
    }
}

pub(super) enum Step {
    Follow(String, String),
    Origin { binding: String, export: String },
    Stars(Vec<String>),
    Done,
}

struct Walk<'a, R> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn PathRemapper,
    stable: bool,
    visited: HashSet<(PathBuf, String)>,
    seen: BTreeSet<String>,
    unread: BTreeSet<PathBuf>,
}

impl<R: ImportResolverFacade> Walk<'_, R> {
    fn resolve(&mut self, path: &Path, export: &str) -> Option<ExportEnd> {
        let export = if export == BOUND_DEFAULT {
            "default"
        } else {
            export
        };
        self.seen.insert(export.to_string());
        if !self
            .visited
            .insert((path.to_path_buf(), export.to_string()))
        {
            return None;
        }
        let Some(file) = self.facts.get(path) else {
            return Some(ExportEnd::NoFacts {
                file: path.to_path_buf(),
            });
        };
        if self.stable && file.blocked_enqueue_exports.contains(export) {
            return None;
        }
        let step = decide(file, export, self.stable);
        match step {
            Step::Follow(specifier, imported) => self.follow(path, &specifier, &imported),
            Step::Origin { binding, export } => Some(ExportEnd::Origin(ExportOrigin {
                file: path.to_path_buf(),
                binding,
                export,
            })),
            Step::Stars(specifiers) => self.stars(path, export, &specifiers),
            Step::Done => None,
        }
    }

    fn follow(&mut self, path: &Path, specifier: &str, export: &str) -> Option<ExportEnd> {
        self.seen.insert(export.to_string());
        let next = self
            .resolver
            .resolve(specifier, path)
            .and_then(|next| self.remapper.remap(&next))?;
        self.resolve(&next, export)
    }

    fn stars(&mut self, path: &Path, export: &str, specifiers: &[String]) -> Option<ExportEnd> {
        let mut matched = None;
        let mut no_facts = Vec::new();
        for specifier in specifiers {
            let base = self.visited.clone();
            let origin = self.follow(path, specifier, export);
            let branch = std::mem::replace(&mut self.visited, base);
            let Some(origin) = origin else {
                continue;
            };
            match origin {
                ExportEnd::NoFacts { file } => no_facts.push(file),
                ExportEnd::Origin(origin) => {
                    if matched.as_ref().is_some_and(|previous| previous != &origin) {
                        return None;
                    }
                    self.visited.extend(branch);
                    matched = Some(origin);
                }
            }
        }
        if let Some(origin) = matched {
            return no_facts.is_empty().then_some(ExportEnd::Origin(origin));
        }
        let first = no_facts.first()?.clone();
        self.unread.extend(no_facts);
        Some(ExportEnd::NoFacts { file: first })
    }
}

#[path = "export_origin_decide.rs"]
mod decide;
use decide::decide;

#[cfg(test)]
#[path = "export_origin_tests.rs"]
mod tests;
