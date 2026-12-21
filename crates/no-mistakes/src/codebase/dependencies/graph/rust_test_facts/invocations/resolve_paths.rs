use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_helpers::{is_external_crate_head, lookup_use, match_decl, RustDeclLookup};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::{Path, PathBuf};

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
        if depth == 0 || segments.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
        }
        let (head, rest) = (&segments[0], &segments[1..]);
        if !absolute {
            if let (Some(parsed), Some(uses_idx)) =
                (self.files.get(file), self.uses_by_file.get(file))
            {
                if let Some(binding) = lookup_use(parsed, uses_idx, mod_path, block_id, head) {
                    if binding.block_id == 0 && self.has_local_item(file, parsed, mod_path, head) {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    let mut expanded = binding.segments.clone();
                    expanded.extend_from_slice(rest);
                    return self.resolve_path(
                        file,
                        &binding.mod_path,
                        0,
                        &expanded,
                        binding.absolute,
                        depth - 1,
                    );
                }
            }
            if matches!(head.as_str(), "self" | "super" | "crate") {
                return self.resolve_anchor(file, mod_path, head, rest).map_or(
                    (ResolvedCallTarget::Unknown, None),
                    |(m_file, m_path, suffix)| {
                        self.resolve_in_module(file, &m_file, &m_path, suffix, depth - 1)
                    },
                );
            }
            if let Some(parsed) = self.files.get(file) {
                if self.has_local_item(file, parsed, mod_path, head) {
                    return self.resolve_in_module(file, file, mod_path, segments, depth - 1);
                }
            }
        }
        if let Some(entry) = self.crate_roots.get(head.as_str()) {
            return match entry {
                Some(crate_root) => self.resolve_in_module(file, crate_root, &[], rest, depth - 1),
                None => (ResolvedCallTarget::Unknown, None),
            };
        }
        if !rest.is_empty()
            && (absolute || is_external_crate_head(head, self.files.get(file), mod_path))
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
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_anchor<'s>(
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

    fn has_local_item(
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

    fn resolve_in_module(
        &self,
        origin: &Path,
        file: &Path,
        mod_path: &[String],
        segments: &[String],
        depth: usize,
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
                let mut expanded = binding.segments.clone();
                expanded.extend_from_slice(&segments[idx + 1..]);
                return self.resolve_path(
                    &cur_file,
                    &binding.mod_path,
                    0,
                    &expanded,
                    binding.absolute,
                    depth - 1,
                );
            }
            return (ResolvedCallTarget::Unknown, None);
        }
        (ResolvedCallTarget::Unknown, None)
    }
}
