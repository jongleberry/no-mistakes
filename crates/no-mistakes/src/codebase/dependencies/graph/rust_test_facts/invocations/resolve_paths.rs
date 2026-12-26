use super::resolve::TargetPair;
use super::resolve_cargo_deps::CrateDepTarget;
use super::resolve_helpers::{
    decide_use_head, is_external_crate_head, lookup_use, UseHeadDecision,
};
use super::resolve_index::RustCallIndex;
use super::resolve_paths_head::HeadExpansion;
use super::resolve_state::ResolveState;
use super::resolve_target::named_functions;
use super::types::ResolveScope;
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
        // Type parameters occupy the type namespace. A same-named concrete
        // item cannot prove either T::method() or a method on a value of T.
        if !absolute && segments.len() > 1 {
            if let Some(parsed) = self
                .files
                .get(file)
                .filter(|p| !p.type_parameters.is_empty())
            {
                let mut block = Some(block_id);
                while let Some(id) = block {
                    if parsed
                        .type_parameters
                        .get(&id)
                        .is_some_and(|names| names.contains(&segments[0]))
                    {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    block = parsed.block_parents[id];
                }
            }
        }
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
                        UseHeadDecision::Expand if !state.is_active(binding) => {
                            match self.expands_head(scope.file, binding, rest, depth, state) {
                                HeadExpansion::Expand if state.enter_use(binding) => {
                                    let result =
                                        self.expand_use(scope.file, binding, rest, depth, state);
                                    state.exit_use(binding);
                                    if matches!(result.0, ResolvedCallTarget::Unknown) {
                                        return self.imported_type_method(scope, binding, segments);
                                    }
                                    return result;
                                }
                                HeadExpansion::Skip => {}
                                HeadExpansion::Expand | HeadExpansion::Undecided => {
                                    return (ResolvedCallTarget::Unknown, None);
                                }
                            }
                        }
                        UseHeadDecision::Expand => {}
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
        if !rest.is_empty() {
            if let Some(dep) = self.lookup_crate_dep(scope.file, head) {
                return match dep {
                    CrateDepTarget::Local(crate_root) => {
                        self.resolve_in_module(scope, (&crate_root, &[]), rest, depth - 1, state)
                    }
                    CrateDepTarget::External(specifier) => (
                        ResolvedCallTarget::ModuleExport {
                            specifier,
                            export_path: rest.join("::"),
                            repository_target: None,
                            callable_id: None,
                        },
                        None,
                    ),
                    CrateDepTarget::Ambiguous(roots) => {
                        let candidates = roots
                            .iter()
                            .flat_map(|root| {
                                let pair = state.glob_query(|state| {
                                    self.resolve_in_module(
                                        scope,
                                        (root, &[]),
                                        rest,
                                        depth - 1,
                                        state,
                                    )
                                });
                                named_functions(&pair)
                            })
                            .collect();
                        self.undecided_target(scope.file, candidates)
                    }
                };
            }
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
}
