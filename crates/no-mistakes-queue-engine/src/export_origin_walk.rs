//! Export-chain traversal shared by the public result and candidate inspection.
use super::decide::{decide, Step};
use super::{ExportEnd, ExportOrigin, FollowKind, FollowedExport};
use crate::extract::FileFacts;
use crate::facts::class_fields::BOUND_DEFAULT;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) struct FollowedExportCandidates {
    pub followed: FollowedExport,
    pub candidates: Vec<ExportOrigin>,
    /// Unread branches, including ones hidden by an ambiguous public result.
    pub unread: Vec<PathBuf>,
    /// A re-export branch whose specifier did not resolve into the project.
    pub unresolved: bool,
}

pub(crate) fn follow_export_candidates<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    export: &str,
    kind: FollowKind,
) -> FollowedExportCandidates {
    follow(facts, resolver, remapper, path, export, kind, None)
}

/// A package constructor is a terminal binding even without installed sources.
pub(crate) fn package_exports<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    export: &str,
) -> (FollowedExportCandidates, BTreeSet<(String, String)>) {
    let mut leaves = BTreeSet::new();
    let candidates = follow(
        facts,
        resolver,
        remapper,
        path,
        export,
        FollowKind::Value,
        Some(&mut leaves),
    );
    (candidates, leaves)
}

fn follow<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    export: &str,
    kind: FollowKind,
    packages: Option<&mut BTreeSet<(String, String)>>,
) -> FollowedExportCandidates {
    let mut walk = Walk {
        packages,
        facts,
        resolver,
        remapper,
        kind,
        visited: HashSet::new(),
        active: Vec::new(),
        origins: Vec::new(),
        no_facts: BTreeSet::new(),
        unresolved: false,
        seen: BTreeSet::new(),
    };
    walk.visit(path, export, false);
    walk.finish()
}

#[path = "export_origin_results.rs"]
mod results;

struct Walk<'a, R> {
    packages: Option<&'a mut BTreeSet<(String, String)>>,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn PathRemapper,
    kind: FollowKind,
    visited: HashSet<(PathBuf, String, bool)>,
    active: Vec<(PathBuf, String, usize)>,
    origins: Vec<(ExportOrigin, String, bool)>,
    no_facts: BTreeSet<PathBuf>,
    unresolved: bool,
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
        if let Some(packages) = &mut self.packages {
            if crate::extract_helpers::is_queue_package(specifier) {
                packages.insert((specifier.to_owned(), export.to_owned()));
                return;
            }
        }
        if let Some(next) = self
            .resolver
            .resolve(specifier, path)
            .and_then(|next| self.remapper.remap(&next))
        {
            self.visit(&next, export, bound_default);
        } else if let Some(packages) = self.packages.as_mut().filter(|_| {
            !specifier.starts_with('.') && !self.resolver.matches_paths_alias(specifier, path)
        }) {
            packages.insert((specifier.to_owned(), export.to_owned()));
        } else {
            self.unresolved = true;
        }
    }
}
