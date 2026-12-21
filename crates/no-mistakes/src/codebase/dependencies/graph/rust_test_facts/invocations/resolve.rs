use super::resolve_helpers::lookup_local;
use super::types::{RustCallKind, RustFileInvocations, RustInvocation, RustLocalKind};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, PathInterner, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput,
};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(super) struct RustCallIndex<'a> {
    pub files: &'a FxHashMap<PathBuf, RustFileInvocations>,
    pub file_crate: FxHashMap<PathBuf, (String, PathBuf)>,
    pub crate_roots: FxHashMap<String, PathBuf>,
    pub child_mod_files: FxHashMap<(PathBuf, Vec<String>, String), PathBuf>,
    pub parent_mod_files: FxHashMap<PathBuf, (PathBuf, Vec<String>)>,
}

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

impl RustCallIndex<'_> {
    pub(super) fn resolve_all(
        &self,
        traversal: CallTraversal,
        interner: &PathInterner,
    ) -> (Vec<Edge>, Vec<NodeId>, Vec<ResolvedCallSite>) {
        let (mut edges, mut callable_nodes, mut sites) = (Vec::new(), Vec::new(), Vec::new());
        let mut sorted_files: Vec<&PathBuf> = self.files.keys().collect();
        sorted_files.sort();
        for file in sorted_files {
            let parsed = &self.files[file];
            for decl in &parsed.decls {
                callable_nodes.push(NodeId::symbol_in(interner, file, &decl.canonical_scope));
            }
            for inv in &parsed.invocations {
                let (target, repo_target) = if inv.in_error_node {
                    (ResolvedCallTarget::Unknown, None)
                } else {
                    self.resolve_invocation(file, parsed, inv)
                };
                push_native_call_site(
                    NativeCallSiteInput {
                        file,
                        caller: inv.caller_scope.clone(),
                        line: inv.line,
                        offset: inv.start_byte as u32,
                        invocation: InvocationKind::Call,
                        source_callee: inv.source_callee.clone(),
                        target,
                        repo_target,
                    },
                    traversal,
                    interner,
                    &mut edges,
                    &mut sites,
                );
            }
        }
        (edges, callable_nodes, sites)
    }

    fn resolve_invocation(
        &self,
        file: &Path,
        parsed: &RustFileInvocations,
        inv: &RustInvocation,
    ) -> TargetPair {
        match &inv.kind {
            RustCallKind::Path { segments, absolute } => {
                if !*absolute && segments.len() == 1 {
                    if let Some(local) =
                        lookup_local(parsed, inv.block_id, &segments[0], inv.start_byte)
                    {
                        return match &local.kind {
                            RustLocalKind::LocalFn { canonical_scope } => (
                                ResolvedCallTarget::RepositoryFunction {
                                    file: file.to_path_buf(),
                                    scope: canonical_scope.clone(),
                                },
                                Some((file.to_path_buf(), canonical_scope.clone())),
                            ),
                            RustLocalKind::Value { .. } => (ResolvedCallTarget::Unknown, None),
                        };
                    }
                }
                self.resolve_path(file, &inv.mod_path, inv.block_id, segments, *absolute, 16)
            }
            RustCallKind::Method {
                receiver_ident,
                receiver_type,
                is_self,
                method,
            } => {
                if *is_self {
                    let Some(mut segs) = inv
                        .impl_type
                        .as_deref()
                        .map(|t| t.split("::").map(str::to_string).collect::<Vec<_>>())
                    else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    segs.push(method.clone());
                    return self.resolve_path(file, &inv.mod_path, inv.block_id, &segs, false, 16);
                }
                let (type_ref, lookup_block) = if let Some(ident) = receiver_ident.as_deref() {
                    let Some(binding) = lookup_local(parsed, inv.block_id, ident, inv.start_byte)
                    else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    match &binding.kind {
                        RustLocalKind::Value { type_ref: Some(tr) } => (tr, binding.block_id),
                        _ => return (ResolvedCallTarget::Unknown, None),
                    }
                } else if let Some(tr) = receiver_type.as_ref() {
                    (tr, inv.block_id)
                } else {
                    return (ResolvedCallTarget::Unknown, None);
                };
                self.resolve_method_on_type_ref(file, &inv.mod_path, lookup_block, type_ref, method)
            }
        }
    }

    pub(super) fn make_repo_target(
        &self,
        origin: &Path,
        target_file: &Path,
        scope: &str,
    ) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if origin == target_file {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: target_file.to_path_buf(),
                    scope: scope.to_string(),
                },
                Some(pair),
            )
        } else {
            let specifier = self
                .file_crate
                .get(target_file)
                .map(|(n, _)| n.clone())
                .unwrap_or_else(|| "crate".to_string());
            (
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path: scope.to_string(),
                    repository_target: Some(pair.clone()),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
