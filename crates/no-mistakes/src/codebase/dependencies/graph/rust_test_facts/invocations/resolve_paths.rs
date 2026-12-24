use super::resolve::TargetPair;
use super::resolve_helpers::{
    decide_use_head, is_external_crate_head, lookup_use, match_decl, RustDeclLookup,
    UseHeadDecision,
};
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_target::{named_functions, same_target};
use super::resolve_type_paths::TypeLookup;
use super::resolve_visibility::ModuleLookupInput;
use super::types::{ResolveScope, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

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
            if let (Some(parsed), Some(uses_idx)) = (
                self.files.get(scope.file),
                self.uses_by_file.get(scope.file),
            ) {
                if let Some(binding) =
                    lookup_use(parsed, uses_idx, scope.mod_path, scope.block_id, head)
                {
                    let has_local_item =
                        self.has_local_item(scope.file, parsed, scope.mod_path, head);
                    match decide_use_head(binding, head, !rest.is_empty(), has_local_item) {
                        UseHeadDecision::Collision => {
                            return (ResolvedCallTarget::Unknown, None);
                        }
                        UseHeadDecision::PreferLocal => {}
                        UseHeadDecision::Expand => {
                            if self.expands_head(scope.file, binding, rest, depth, state)
                                && state.enter_use(binding)
                            {
                                let result =
                                    self.expand_use(scope.file, binding, rest, depth, state);
                                state.exit_use(binding);
                                if matches!(result.0, ResolvedCallTarget::Unknown) {
                                    // `use models::Config;` and `impl Config`
                                    // here: the methods are not in `models`.
                                    return self.imported_type_method(scope, binding, segments);
                                }
                                return result;
                            }
                        }
                    }
                }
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
        if let Some(entry) = self.crate_roots.get(head.as_str()) {
            return match entry {
                Some(crate_root) => {
                    self.resolve_in_module(scope, (crate_root, &[]), rest, depth - 1, state)
                }
                None => (ResolvedCallTarget::Unknown, None),
            };
        }
        if !rest.is_empty()
            && (absolute
                || is_external_crate_head(head, self.files.get(scope.file), scope.mod_path))
        {
            return (
                ResolvedCallTarget::ModuleExport {
                    specifier: head.clone(),
                    export_path: rest.join("::"),
                    repository_target: None,
                    callable_id: None,
                },
                None,
            );
        }
        if !absolute {
            return self.resolve_through_globs(scope, segments, depth - 1, state);
        }
        (ResolvedCallTarget::Unknown, None)
    }
    /// The method of an imported type, when this module has the `impl`.
    fn imported_type_method(
        &self,
        scope: ResolveScope<'_>,
        binding: &RustUseBinding,
        segments: &[String],
    ) -> TargetPair {
        let here = ModuleLookupInput {
            viewer: (scope.file, scope.mod_path),
            file: scope.file,
            mod_path: scope.mod_path,
            gated: false,
        };
        let of_module = self
            .module_use(here, &segments[0])
            .is_some_and(|(found, _)| std::ptr::eq(found, binding));
        let decl = self
            .files
            .get(scope.file)
            .filter(|_| of_module && segments.len() == 2)
            .map(|parsed| match_decl(parsed, scope.mod_path, segments));
        match decl {
            Some(RustDeclLookup::Found(decl)) => {
                self.make_repo_target(scope.file, scope.file, &decl.canonical_scope)
            }
            _ => (ResolvedCallTarget::Unknown, None),
        }
    }

    /// Whether the import of a path head leads to the rest of the path. After
    /// `use x::x`, the head of `x::item` is the crate `x`, unless `x::x` is a
    /// module or a type: only those have a path below them.
    fn expands_head(
        &self,
        file: &Path,
        binding: &RustUseBinding,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> bool {
        let names_itself = binding.segments.len() > 1
            && binding.segments.first() == Some(&binding.alias)
            && !rest.is_empty();
        if !names_itself {
            return true;
        }
        // The import stays entered, so that its own path cannot start at it.
        let entered = state.enter_use(binding);
        let target = self.expand_type_use(file, binding, &[], depth, state);
        if entered {
            state.exit_use(binding);
        }
        matches!(target, TypeLookup::Found(_))
    }

    /// The answer that a path has from each module it can start at. When the
    /// answers differ, each one is possible.
    fn agreed_target(&self, origin: &Path, mut results: Vec<TargetPair>) -> TargetPair {
        let agreed = results
            .windows(2)
            .all(|pair| same_target(&pair[0], &pair[1]));
        if agreed {
            return results.pop().unwrap_or((ResolvedCallTarget::Unknown, None));
        }
        let candidates = results.iter().flat_map(named_functions).collect();
        self.undecided_target(origin, candidates)
    }
}
