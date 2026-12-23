use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_state::ResolveState;
use super::types::{ResolveScope, RustFileInvocations, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::fx::{fx_map, FxHashMap};
use std::path::PathBuf;

pub(super) type GlobUseIndex<'a> = FxHashMap<usize, Vec<&'a RustUseBinding>>;

pub(super) fn build_glob_use_index(parsed: &RustFileInvocations) -> GlobUseIndex<'_> {
    let mut by_block = fx_map();
    for binding in parsed.uses.iter().filter(|u| u.is_glob) {
        by_block
            .entry(binding.block_id)
            .or_insert_with(Vec::new)
            .push(binding);
    }
    by_block
}

impl RustCallIndex<'_> {
    pub(super) fn resolve_through_globs(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        if depth == 0 || segments.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
        }
        let Some(parsed) = self.files.get(scope.file) else {
            return (ResolvedCallTarget::Unknown, None);
        };
        let Some(globs) = self.glob_uses_by_file.get(scope.file) else {
            return (ResolvedCallTarget::Unknown, None);
        };
        let mut visible = Vec::new();
        let mut block = Some(scope.block_id);
        while let Some(id) = block {
            if let Some(bucket) = globs.get(&id) {
                visible.extend(
                    bucket
                        .iter()
                        .copied()
                        .filter(|binding| binding.mod_path == scope.mod_path),
                );
            }
            block = parsed.block_parents.get(id).copied().flatten();
        }

        let mut matches: Vec<(PathBuf, String)> = Vec::new();
        let mut selected: Option<TargetPair> = None;
        for binding in visible {
            if !state.enter_use(binding) {
                continue;
            }
            let binding_scope = ResolveScope {
                file: scope.file,
                mod_path: &binding.mod_path,
                block_id: binding.block_id,
            };
            let target_module = self.resolve_module_path(
                binding_scope,
                &binding.segments,
                binding.absolute,
                depth - 1,
                state,
            );
            if let Some((target_file, target_mod)) = target_module {
                let candidate = self.resolve_in_module(
                    scope.file,
                    &target_file,
                    &target_mod,
                    segments,
                    depth - 1,
                    state,
                );
                if let Some(repo) = candidate.1.clone() {
                    if !matches.contains(&repo) {
                        matches.push(repo);
                        if selected.is_none() {
                            selected = Some(candidate);
                        }
                    }
                }
            }
            state.exit_use(binding);
        }
        if matches.len() == 1 {
            return selected.unwrap_or((ResolvedCallTarget::Unknown, None));
        }
        (ResolvedCallTarget::Unknown, None)
    }
}
