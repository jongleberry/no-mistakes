use super::resolve::TargetPair;
use super::resolve_index::RustCallIndex;
use super::resolve_visibility::ModuleLookup;
use crate::codebase::dependencies::graph::{
    CallTraversal, KnownCallTarget, NodeId, PathInterner, ResolvedCallAlternatives,
    ResolvedCallCandidate, ResolvedCallTarget,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) type RepoTarget = (PathBuf, String);

impl RustCallIndex<'_> {
    pub(super) fn make_repo_target(
        &self,
        origin: &Path,
        target_file: &Path,
        scope: &str,
    ) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if origin == target_file {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: Arc::from(target_file),
                    scope: Arc::from(scope),
                },
                Some(pair),
            )
        } else {
            let specifier = match self.file_crates.get(target_file).map(Vec::as_slice) {
                Some([(name, _)]) => name.clone(),
                _ => "crate".to_string(),
            };
            (
                ResolvedCallTarget::ModuleExport {
                    specifier: Arc::from(specifier),
                    export_path: Arc::from(scope),
                    repository_target: Some(Box::new((Arc::from(target_file), Arc::from(scope)))),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }

    /// The target of a call that no single function is proven to answer. It
    /// has no edge, but it names every function that can be the callee.
    pub(super) fn undecided_target(
        &self,
        origin: &Path,
        candidates: Vec<RepoTarget>,
    ) -> TargetPair {
        if candidates.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
        }
        let known = candidates
            .iter()
            .filter_map(|(file, scope)| {
                let target = match self.make_repo_target(origin, file, scope).0 {
                    ResolvedCallTarget::RepositoryFunction { file, scope } => {
                        KnownCallTarget::RepositoryFunction { file, scope }
                    }
                    ResolvedCallTarget::ModuleExport {
                        specifier,
                        export_path,
                        repository_target,
                        callable_id,
                    } => KnownCallTarget::ModuleExport {
                        specifier,
                        export_path,
                        repository_target,
                        callable_id,
                    },
                    _ => return None,
                };
                Some(ResolvedCallCandidate { target, node: None })
            })
            .collect();
        let alternatives = ResolvedCallAlternatives::new(known, true);
        (
            ResolvedCallTarget::Alternatives(Arc::new(alternatives)),
            None,
        )
    }

    pub(super) fn target_of(&self, origin: &Path, lookup: ModuleLookup) -> TargetPair {
        match lookup {
            ModuleLookup::Found(pair) => pair,
            ModuleLookup::Undecided(candidates) => self.undecided_target(origin, candidates),
            ModuleLookup::Empty => (ResolvedCallTarget::Unknown, None),
        }
    }
}

/// The repository function of a candidate.
fn repository_function(target: &KnownCallTarget) -> Option<RepoTarget> {
    match target {
        KnownCallTarget::RepositoryFunction { file, scope } => {
            Some((file.to_path_buf(), scope.to_string()))
        }
        KnownCallTarget::ModuleExport {
            repository_target, ..
        } => repository_target
            .as_deref()
            .map(|(file, scope)| (file.to_path_buf(), scope.to_string())),
        KnownCallTarget::Global { .. } => None,
    }
}

/// Every repository function a resolved pair names, proven or possible.
pub(super) fn named_functions(pair: &TargetPair) -> Vec<RepoTarget> {
    if let ResolvedCallTarget::Alternatives(alternatives) = &pair.0 {
        return alternatives
            .known()
            .iter()
            .filter_map(|candidate| repository_function(&candidate.target))
            .collect();
    }
    pair.1.iter().cloned().collect()
}

/// Two answers for one call are the same when they name the same function.
pub(super) fn same_target(left: &TargetPair, right: &TargetPair) -> bool {
    match (&left.1, &right.1) {
        (Some(left), Some(right)) => left == right,
        (None, None) => left.0 == right.0,
        _ => false,
    }
}

/// Give each candidate its graph node, within the traversal of the plan.
pub(super) fn with_candidate_nodes(
    target: ResolvedCallTarget,
    file: &Path,
    traversal: CallTraversal,
    interner: &PathInterner,
) -> ResolvedCallTarget {
    let ResolvedCallTarget::Alternatives(alternatives) = &target else {
        return target;
    };
    let known = alternatives
        .known()
        .iter()
        .map(|candidate| ResolvedCallCandidate {
            target: candidate.target.clone(),
            node: repository_function(&candidate.target)
                .filter(|(path, _)| traversal != CallTraversal::File || path == file)
                .map(|(path, scope)| NodeId::symbol_in(interner, &path, &scope)),
        })
        .collect();
    let filled = ResolvedCallAlternatives::new(known, alternatives.has_unknown);
    ResolvedCallTarget::Alternatives(Arc::new(filled))
}
