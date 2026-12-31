use super::resolve::TargetPair;
use super::resolve_cargo_deps::CrateDepTarget;
use super::resolve_helpers::is_prelude_call;
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_target::{named_functions, RepoTarget};
use super::resolve_visibility::ModuleLookup;
use super::types::ResolveScope;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;
use std::sync::Arc;

impl RustCallIndex<'_> {
    pub(super) fn resolve_path(
        &self,
        file: &Path,
        mod_path: &[String],
        block_id: usize,
        segments: &[String],
        absolute: bool,
        depth: usize,
    ) -> TargetPair {
        let mut state = ResolveState::default();
        let scope = ResolveScope {
            file,
            mod_path,
            block_id,
        };
        if !absolute && segments.len() > 1 {
            if let Some(target) = self.generic_target(scope, segments, depth) {
                return target;
            }
        }
        self.resolve_path_inner(scope, segments, absolute, depth, &mut state)
    }

    pub(super) fn resolve_path_inner(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        absolute: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        if depth == 0 || segments.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
        }
        let (head, rest) = (&segments[0], &segments[1..]);
        if !absolute {
            if let Some(found) = self.resolve_use_head(scope, segments, depth, state) {
                return found;
            }
            if matches!(head.as_str(), "self" | "super" | "crate") {
                let (anchors, suffix) =
                    self.resolve_anchors(scope.file, scope.mod_path, head, rest);
                let results: Vec<TargetPair> = anchors
                    .iter()
                    .map(|(file, mod_path)| {
                        self.resolve_in_module(scope, (file, mod_path), suffix, depth - 1, state)
                    })
                    .collect();
                return self.agreed_target(scope.file, results);
            }
            if let Some(parsed) = self.files.get(scope.file) {
                if self.has_local_item(scope.file, parsed, scope.mod_path, head) {
                    let here = (scope.file, scope.mod_path);
                    return self.resolve_in_module(scope, here, segments, depth - 1, state);
                }
            }
        }
        let mut glob_candidates: Option<Vec<RepoTarget>> = None;
        if !absolute {
            match self.lookup_through_globs(scope, segments, depth - 1, state) {
                ModuleLookup::Found(pair) => return pair,
                ModuleLookup::Undecided(possible) => {
                    if rest.is_empty() {
                        return self.undecided_target(scope.file, possible);
                    }
                    glob_candidates = Some(possible);
                }
                ModuleLookup::Empty => {}
            }
        }
        if !rest.is_empty() {
            if let Some(dep) = self.lookup_crate_dep(scope.file, head) {
                let dep_target = self.resolve_crate_dep(scope, dep, rest, depth, state);
                return match glob_candidates {
                    Some(mut possible) => {
                        possible.extend(named_functions(&dep_target));
                        self.undecided_target(scope.file, possible)
                    }
                    None => dep_target,
                };
            }
        }
        if let Some(possible) = glob_candidates {
            return self.undecided_target(scope.file, possible);
        }
        // Only fall back to the prelude after local names, imports, globs
        // and Cargo dependencies have had the opportunity to shadow it.
        if !absolute && is_prelude_call(head, rest) {
            return external(
                "std".into(),
                format!("prelude::v1::{}", segments.join("::")),
            );
        }
        // A use path or leading :: alone cannot prove a non-workspace crate.
        if !rest.is_empty() && matches!(head.as_str(), "std" | "core" | "alloc" | "proc_macro") {
            return external(head.clone(), rest.join("::"));
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_crate_dep(
        &self,
        scope: ResolveScope<'_>,
        dep: CrateDepTarget,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        match dep {
            CrateDepTarget::Local(crate_root) => {
                self.resolve_in_module(scope, (&crate_root, &[]), rest, depth - 1, state)
            }
            CrateDepTarget::External(specifier) => external(specifier, rest.join("::")),
            CrateDepTarget::Ambiguous(roots) => {
                let candidates = roots
                    .iter()
                    .flat_map(|root| {
                        let pair = state.glob_query(|state| {
                            self.resolve_in_module(scope, (root, &[]), rest, depth - 1, state)
                        });
                        named_functions(&pair)
                    })
                    .collect();
                self.undecided_target(scope.file, candidates)
            }
        }
    }
}

fn external(specifier: String, export_path: String) -> TargetPair {
    (
        ResolvedCallTarget::ModuleExport {
            specifier: Arc::from(specifier),
            export_path: Arc::from(export_path),
            repository_target: None,
            callable_id: None,
        },
        None,
    )
}
