use super::resolve::RustCallIndex;
use super::resolve_helpers::{decide_use_head, lookup_use, UseHeadDecision};
use super::resolve_state::ResolveState;
use super::types::ResolveScope;
use std::path::{Path, PathBuf};

impl RustCallIndex<'_> {
    pub(super) fn resolve_module_path(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        absolute: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<(PathBuf, Vec<String>)> {
        if depth == 0 {
            return None;
        }
        let Some((head, rest)) = segments.split_first() else {
            return Some((scope.file.to_path_buf(), scope.mod_path.to_vec()));
        };
        if !absolute {
            if matches!(head.as_str(), "self" | "super" | "crate") {
                let (anchor_file, anchor_mod, suffix) =
                    self.resolve_anchor(scope.file, scope.mod_path, head, rest)?;
                return self.resolve_module_tail(
                    &anchor_file,
                    &anchor_mod,
                    suffix,
                    depth - 1,
                    state,
                );
            }
            if let (Some(parsed), Some(uses_idx)) = (
                self.files.get(scope.file),
                self.uses_by_file.get(scope.file),
            ) {
                if let Some(binding) =
                    lookup_use(parsed, uses_idx, scope.mod_path, scope.block_id, head)
                {
                    // Module resolution shares the item resolver's precedence
                    // rules through `decide_use_head`; a local module always
                    // shadows a self-referential binding (`mod config;
                    // use config::config;`), so `rest` counts as non-empty.
                    let has_local_module = self.has_child_module(scope.file, scope.mod_path, head);
                    match decide_use_head(binding, head, true, has_local_module) {
                        UseHeadDecision::Collision => return None,
                        UseHeadDecision::PreferLocal => {}
                        UseHeadDecision::Expand => {
                            if state.enter_use(binding) {
                                let mut expanded = binding.segments.clone();
                                expanded.extend_from_slice(rest);
                                let next_scope = ResolveScope {
                                    file: scope.file,
                                    mod_path: &binding.mod_path,
                                    block_id: binding.block_id,
                                };
                                let result = self.resolve_module_path(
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
                }
            }
            if self.has_child_module(scope.file, scope.mod_path, head) {
                return self.resolve_module_tail(
                    scope.file,
                    scope.mod_path,
                    segments,
                    depth - 1,
                    state,
                );
            }
        }
        let Some(Some(crate_root)) = self.crate_roots.get(head.as_str()) else {
            return None;
        };
        self.resolve_module_tail(crate_root, &[], rest, depth - 1, state)
    }

    fn resolve_module_tail(
        &self,
        file: &Path,
        mod_path: &[String],
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<(PathBuf, Vec<String>)> {
        if depth == 0 {
            return None;
        }
        let (mut cur_file, mut cur_mod) = (file.to_path_buf(), mod_path.to_vec());
        for (idx, seg) in segments.iter().enumerate() {
            if let Some(child_file) =
                self.child_mod_files
                    .get(&(cur_file.clone(), cur_mod.clone(), seg.clone()))
            {
                (cur_file, cur_mod) = (child_file.clone(), Vec::new());
                continue;
            }
            let parsed = self.files.get(&cur_file)?;
            if parsed
                .inline_mods
                .iter()
                .any(|(m, n)| *m == cur_mod && n == seg)
            {
                cur_mod.push(seg.clone());
                continue;
            }
            if let Some(binding) = self
                .uses_by_file
                .get(cur_file.as_path())
                .and_then(|idx| lookup_use(parsed, idx, &cur_mod, 0, seg))
            {
                if !state.enter_use(binding) {
                    return None;
                }
                let mut expanded = binding.segments.clone();
                expanded.extend_from_slice(&segments[idx + 1..]);
                let next_scope = ResolveScope {
                    file: &cur_file,
                    mod_path: &binding.mod_path,
                    block_id: binding.block_id,
                };
                let result = self.resolve_module_path(
                    next_scope,
                    &expanded,
                    binding.absolute,
                    depth - 1,
                    state,
                );
                state.exit_use(binding);
                return result;
            }
            return None;
        }
        Some((cur_file, cur_mod))
    }

    fn has_child_module(&self, file: &Path, mod_path: &[String], segment: &str) -> bool {
        self.child_mod_files.contains_key(&(
            file.to_path_buf(),
            mod_path.to_vec(),
            segment.to_string(),
        )) || self.files.get(file).is_some_and(|parsed| {
            parsed
                .inline_mods
                .iter()
                .any(|(m, n)| m == mod_path && n == segment)
        })
    }
}
