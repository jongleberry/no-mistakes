use super::resolve::TargetPair;
use super::resolve_helpers::lookup_local;
use super::resolve_index::RustCallIndex;
use super::types::{RustLocalKind, RustTypeRef};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::{Path, PathBuf};

impl RustCallIndex<'_> {
    pub(super) fn resolve_method_on_type_ref(
        &self,
        file: &Path,
        mod_path: &[String],
        mut block_id: usize,
        type_ref: &RustTypeRef,
        method: &str,
        impl_type: Option<(&str, usize)>,
    ) -> TargetPair {
        match type_ref {
            RustTypeRef::Path(path) => {
                let segs = &path.segments;
                let mut full = if segs.first().map(String::as_str) == Some("Self") {
                    let Some((ty, owner_block)) = impl_type else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    block_id = owner_block;
                    let mut substituted: Vec<String> = ty.split("::").map(str::to_string).collect();
                    substituted.extend_from_slice(&segs[1..]);
                    substituted
                } else {
                    segs.clone()
                };
                full.push(method.to_string());
                self.resolve_path(file, mod_path, block_id, &full, path.absolute, 16)
            }
            RustTypeRef::CallReturn {
                segments,
                absolute,
                call_offset,
            } => {
                let substituted;
                let mut callee_segments = segments.clone();
                if !*absolute && callee_segments.first().map(String::as_str) == Some("Self") {
                    let Some((ty, owner_block)) = impl_type else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    block_id = owner_block;
                    substituted = ty
                        .split("::")
                        .map(str::to_string)
                        .chain(callee_segments[1..].iter().cloned())
                        .collect::<Vec<_>>();
                    callee_segments = substituted;
                }
                let Some((decl_file, scope)) = self.resolve_call_return_callee(
                    file,
                    mod_path,
                    block_id,
                    &callee_segments,
                    *absolute,
                    *call_offset,
                ) else {
                    return (ResolvedCallTarget::Unknown, None);
                };
                let matching: Vec<_> = self
                    .files
                    .get(&decl_file)
                    .map(|p| {
                        p.decls
                            .iter()
                            .filter(|d| d.canonical_scope == scope)
                            .collect()
                    })
                    .unwrap_or_default();
                let [decl] = matching.as_slice() else {
                    return (ResolvedCallTarget::Unknown, None);
                };
                let Some(ret) = decl.return_type.as_ref() else {
                    return (ResolvedCallTarget::Unknown, None);
                };
                let ret_segs = ret.segments.as_slice();
                let mut type_segs = if ret_segs == ["Self"] {
                    let Some(owner) = decl.owner_type.as_deref() else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    owner.split("::").map(str::to_string).collect::<Vec<_>>()
                } else {
                    ret_segs.to_vec()
                };
                type_segs.push(method.to_string());
                let (target, repo_target) = self.resolve_path(
                    &decl_file,
                    &decl.mod_path,
                    decl.block_id,
                    &type_segs,
                    ret.absolute,
                    16,
                );
                match repo_target {
                    Some((target_file, target_scope)) => {
                        self.make_repo_target(file, &target_file, &target_scope)
                    }
                    None => (target, None),
                }
            }
        }
    }

    fn resolve_call_return_callee(
        &self,
        file: &Path,
        mod_path: &[String],
        block_id: usize,
        segments: &[String],
        absolute: bool,
        call_offset: usize,
    ) -> Option<(PathBuf, String)> {
        if !absolute && segments.len() == 1 {
            if let (Some(parsed), Some(idx)) = (self.files.get(file), self.locals_by_file.get(file))
            {
                if let Some(local) = lookup_local(parsed, idx, block_id, &segments[0], call_offset)
                {
                    return match &local.kind {
                        RustLocalKind::LocalFn { canonical_scope } => {
                            Some((file.to_path_buf(), canonical_scope.clone()))
                        }
                        RustLocalKind::Value { .. } => None,
                    };
                }
            }
        }
        self.resolve_path(file, mod_path, block_id, segments, absolute, 16)
            .1
    }
}
