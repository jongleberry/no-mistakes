use super::resolve::{RustCallIndex, TargetPair};
use super::types::RustTypeRef;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

impl RustCallIndex<'_> {
    pub(super) fn resolve_method_on_type_ref(
        &self,
        file: &Path,
        mod_path: &[String],
        block_id: usize,
        type_ref: &RustTypeRef,
        method: &str,
    ) -> TargetPair {
        match type_ref {
            RustTypeRef::Path(segs) => {
                let mut full = segs.clone();
                full.push(method.to_string());
                self.resolve_path(file, mod_path, block_id, &full, false, 16)
            }
            RustTypeRef::CallReturn { segments, absolute } => {
                let (_, Some((decl_file, scope))) =
                    self.resolve_path(file, mod_path, block_id, segments, *absolute, 16)
                else {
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
                let Some(ret_segs) = decl.return_type.as_deref() else {
                    return (ResolvedCallTarget::Unknown, None);
                };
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
                    false,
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
}
