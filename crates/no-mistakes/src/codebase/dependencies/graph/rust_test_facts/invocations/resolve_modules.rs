use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_helpers::{lookup_use, match_decl, RustDeclLookup};
use super::resolve_state::ResolveState;
use super::resolve_visibility::{GlobGate, ModuleLookup, ModuleLookupInput, RustVisibilityCheck};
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
            || parsed
                .types
                .iter()
                .any(|(m, n, _)| m == mod_path && n == head)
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
        match self.lookup_in_module(
            ModuleLookupInput {
                origin,
                file,
                mod_path,
                gate: GlobGate::Ungated,
            },
            segments,
            depth,
            state,
        ) {
            ModuleLookup::Found(pair) => pair,
            _ => (ResolvedCallTarget::Unknown, None),
        }
    }

    pub(super) fn lookup_in_module(
        &self,
        input: ModuleLookupInput<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> ModuleLookup {
        if depth == 0 || segments.is_empty() {
            return ModuleLookup::Undecided;
        }
        let (origin, file, mod_path, gate) = (input.origin, input.file, input.mod_path, input.gate);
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
                return ModuleLookup::Undecided;
            };
            if parsed
                .inline_mods
                .iter()
                .any(|(m, n)| *m == cur_mod && n == seg)
            {
                cur_mod.push(seg.clone());
                continue;
            }
            let mut undecided = false;
            match match_decl(parsed, &cur_mod, &segments[idx..]) {
                RustDeclLookup::Found(decl) => {
                    match self.decl_gate_check(gate, parsed, &cur_file, &cur_mod, decl) {
                        RustVisibilityCheck::Visible => {
                            let pair =
                                self.make_repo_target(origin, &cur_file, &decl.canonical_scope);
                            return ModuleLookup::Found(pair);
                        }
                        RustVisibilityCheck::Hidden => {}
                        RustVisibilityCheck::Undecided => undecided = true,
                    }
                }
                RustDeclLookup::Ambiguous => return ModuleLookup::Undecided,
                RustDeclLookup::NotFound => {}
            }
            if let Some(binding) = self
                .uses_by_file
                .get(cur_file.as_path())
                .and_then(|idx| lookup_use(parsed, idx, &cur_mod, 0, seg))
            {
                match self.use_gate_check(gate, &cur_file, &cur_mod, binding) {
                    RustVisibilityCheck::Visible => {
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
                            return match result.1 {
                                Some(_) => ModuleLookup::Found(result),
                                None if matches!(result.0, ResolvedCallTarget::Unknown) => {
                                    ModuleLookup::Undecided
                                }
                                None => ModuleLookup::Found(result),
                            };
                        }
                        undecided = true;
                    }
                    RustVisibilityCheck::Hidden => {}
                    RustVisibilityCheck::Undecided => undecided = true,
                }
            }
            return if undecided {
                ModuleLookup::Undecided
            } else {
                ModuleLookup::Empty
            };
        }
        ModuleLookup::Undecided
    }
}
