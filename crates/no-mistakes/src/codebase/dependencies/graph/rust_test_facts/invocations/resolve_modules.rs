use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_helpers::{lookup_use, match_decl, RustDeclLookup};
use super::resolve_state::ResolveState;
use super::types::ResolveScope;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::{Path, PathBuf};

impl RustCallIndex<'_> {
    pub(super) fn resolve_anchor<'s>(
        &self,
        file: &Path,
        mod_path: &[String],
        head: &str,
        rest: &'s [String],
    ) -> Option<(PathBuf, Vec<String>, &'s [String])> {
        match head {
            "self" => Some((file.to_path_buf(), mod_path.to_vec(), rest)),
            "crate" => Some((self.file_crate.get(file)?.1.clone(), Vec::new(), rest)),
            "super" => {
                let (mut cur_file, mut cur_mod, mut suffix) =
                    (file.to_path_buf(), mod_path.to_vec(), rest);
                loop {
                    if cur_mod.pop().is_none() {
                        let Some((pf, pm)) = self.parent_mod_files.get(&cur_file)? else {
                            return None;
                        };
                        (cur_file, cur_mod) = (pf.clone(), pm.clone());
                    }
                    let Some((next, tail)) = suffix.split_first() else {
                        break;
                    };
                    if next != "super" {
                        break;
                    }
                    suffix = tail;
                }
                Some((cur_file, cur_mod, suffix))
            }
            _ => None,
        }
    }

    pub(super) fn has_local_item(
        &self,
        file: &Path,
        parsed: &super::types::RustFileInvocations,
        mod_path: &[String],
        head: &str,
    ) -> bool {
        self.child_mod_files.contains_key(&(
            file.to_path_buf(),
            mod_path.to_vec(),
            head.to_string(),
        )) || parsed
            .inline_mods
            .iter()
            .any(|(m, n)| m == mod_path && n == head)
            || parsed.types.iter().any(|(m, n)| m == mod_path && n == head)
            || parsed.decls.iter().any(|d| {
                !d.is_local_fn && d.mod_path == mod_path && d.owner_type.is_none() && d.name == head
            })
    }

    pub(super) fn resolve_in_module(
        &self,
        origin: &Path,
        file: &Path,
        mod_path: &[String],
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        if depth == 0 || segments.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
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
            let Some(parsed) = self.files.get(&cur_file) else {
                return (ResolvedCallTarget::Unknown, None);
            };
            if parsed
                .inline_mods
                .iter()
                .any(|(m, n)| *m == cur_mod && n == seg)
            {
                cur_mod.push(seg.clone());
                continue;
            }
            match match_decl(parsed, &cur_mod, &segments[idx..]) {
                RustDeclLookup::Found(decl) => {
                    return self.make_repo_target(origin, &cur_file, &decl.canonical_scope);
                }
                RustDeclLookup::Ambiguous => return (ResolvedCallTarget::Unknown, None),
                RustDeclLookup::NotFound => {}
            }
            if let Some(binding) = self
                .uses_by_file
                .get(cur_file.as_path())
                .and_then(|idx| lookup_use(parsed, idx, &cur_mod, 0, seg))
            {
                if state.enter_use(binding) {
                    let mut expanded = binding.segments.clone();
                    expanded.extend_from_slice(&segments[idx + 1..]);
                    let next_scope = ResolveScope {
                        file: &cur_file,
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
            return (ResolvedCallTarget::Unknown, None);
        }
        (ResolvedCallTarget::Unknown, None)
    }
}
