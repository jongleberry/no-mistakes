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
    pub origin_requested: Option<String>,
    pub via_bound_default: bool,
    pub seen: Vec<String>,
    pub unread: Vec<PathBuf>,
}

/// `Stable` is an enqueue string: a blocked export stops the walk, and an
/// explicit export with no value does not continue into `export *`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowKind {
    Value,
    Stable,
    JobName,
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
        kind,
        visited: HashSet::new(),
        active: Vec::new(),
        origins: Vec::new(),
        no_facts: BTreeSet::new(),
        seen: BTreeSet::new(),
    };
    walk.visit(path, export, false);
    let (end, origin_requested, via_bound_default, unread) =
        if walk.origins.len() == 1 && walk.no_facts.is_empty() {
            let (origin, requested, via_bound_default) = walk.origins.remove(0);
            (
                Some(ExportEnd::Origin(origin)),
                Some(requested),
                via_bound_default,
                Vec::new(),
            )
        } else if walk.origins.is_empty() {
            let unread: Vec<_> = walk.no_facts.into_iter().collect();
            let end = unread
                .first()
                .cloned()
                .map(|file| ExportEnd::NoFacts { file });
            (end, None, false, unread)
        } else {
            (None, None, false, Vec::new())
        };
    FollowedExport {
        end,
        origin_requested,
        via_bound_default,
        seen: walk.seen.into_iter().collect(),
        unread,
    }
}

struct Walk<'a, R> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn PathRemapper,
    kind: FollowKind,
    visited: HashSet<(PathBuf, String, bool)>,
    active: Vec<(PathBuf, String, usize)>,
    origins: Vec<(ExportOrigin, String, bool)>,
    no_facts: BTreeSet<PathBuf>,
    seen: BTreeSet<String>,
}

impl<R: ImportResolverFacade> Walk<'_, R> {
    fn visit(&mut self, path: &Path, export: &str, bound_default: bool) {
        let bound_default = bound_default || export == BOUND_DEFAULT;
        let export = match export {
            BOUND_DEFAULT => "default",
            other => other,
        };
        self.seen.insert(export.to_string());
        let mut segments = export.split(no_mistakes_ts_facts::ast::namespace_path::SEPARATOR);
        let head = segments.next().unwrap_or_default();
        let depth = segments.count();
        // Each step rewrites only the head. The earlier tail is untouched
        // exactly when no intervening step dipped below its segment count.
        let mut minimum = depth;
        for (file, name, prior) in self.active.iter().rev() {
            if *prior < depth && *prior <= minimum && file == path && name == head {
                return;
            }
            minimum = minimum.min(*prior);
        }
        let key = (path.to_path_buf(), export.to_string(), bound_default);
        if !self.visited.insert(key) {
            return;
        }
        let Some(file) = self.facts.get(path) else {
            self.no_facts.insert(path.to_path_buf());
            return;
        };
        if self.kind == FollowKind::JobName && file.mutable_exported_strings.contains(export) {
            return;
        }
        if self.kind == FollowKind::Stable && file.blocked_enqueue_exports.contains(export) {
            return;
        }
        self.active.push((path.to_owned(), head.to_owned(), depth));
        match decide(file, export, self.kind == FollowKind::Stable) {
            Step::Follow(specifier, imported) => {
                self.follow(path, &specifier, &imported, bound_default);
            }
            Step::Origin {
                binding,
                export: canonical,
            } => {
                let origin = ExportOrigin {
                    file: path.to_path_buf(),
                    binding,
                    export: canonical,
                };
                if let Some((_, _, existing)) = self
                    .origins
                    .iter_mut()
                    .find(|(found, _, _)| found == &origin)
                {
                    *existing |= bound_default;
                } else {
                    self.origins
                        .push((origin, export.to_string(), bound_default));
                }
            }
            Step::Stars(specifiers) => {
                for specifier in specifiers {
                    self.follow(path, &specifier, export, bound_default);
                }
            }
            Step::Done => {}
        }
        self.active.pop();
    }

    fn follow(&mut self, path: &Path, specifier: &str, export: &str, bound_default: bool) {
        self.seen.insert(export.to_string());
        if let Some(next) = self
            .resolver
            .resolve(specifier, path)
            .and_then(|next| self.remapper.remap(&next))
        {
            self.visit(&next, export, bound_default);
        }
    }
}

#[path = "export_origin_decide.rs"]
mod decide;
pub(crate) use decide::imported_binding;
use decide::{decide, Step};

#[cfg(test)]
#[path = "export_origin_tests.rs"]
mod tests;
