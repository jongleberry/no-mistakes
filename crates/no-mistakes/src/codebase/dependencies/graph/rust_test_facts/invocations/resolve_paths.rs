use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_helpers::{is_external_crate_head, lookup_use};
use super::resolve_state::ResolveState;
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
                    let self_referential = binding.segments.first() == Some(head);
                    let has_local_item =
                        self.has_local_item(scope.file, parsed, scope.mod_path, head);
                    let prefer_local_item = has_local_item && self_referential && !rest.is_empty();
                    if binding.block_id == 0 && has_local_item && !self_referential {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    if !prefer_local_item && state.enter_use(binding) {
                        let mut expanded = binding.segments.clone();
                        expanded.extend_from_slice(rest);
                        let next_scope = ResolveScope {
                            file: scope.file,
                            mod_path: &binding.mod_path,
                            block_id: 0,
                        };
                        let result = self.resolve_path_inner(
                            next_scope,
                            &expanded,
                            binding.absolute,
                            depth - 1,
                            state,
                        );
                        state.exit_use(binding);
                        return result;
                    }
                }
            }
            if matches!(head.as_str(), "self" | "super" | "crate") {
                return self
                    .resolve_anchor(scope.file, scope.mod_path, head, rest)
                    .map_or(
                        (ResolvedCallTarget::Unknown, None),
                        |(m_file, m_path, suffix)| {
                            self.resolve_in_module(
                                scope.file,
                                &m_file,
                                &m_path,
                                suffix,
                                depth - 1,
                                state,
                            )
                        },
                    );
            }
            if let Some(parsed) = self.files.get(scope.file) {
                if self.has_local_item(scope.file, parsed, scope.mod_path, head) {
                    return self.resolve_in_module(
                        scope.file,
                        scope.file,
                        scope.mod_path,
                        segments,
                        depth - 1,
                        state,
                    );
                }
            }
        }
        if let Some(entry) = self.crate_roots.get(head.as_str()) {
            return match entry {
                Some(crate_root) => {
                    self.resolve_in_module(scope.file, crate_root, &[], rest, depth - 1, state)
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
}
