use super::resolve_helpers::lookup_local;
use super::types::{RustCallKind, RustFileInvocations, RustInvocation, RustLocalKind};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, EdgeKind, NodeId, PathInterner, ResolvedCallSite, ResolvedCallTarget,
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
                let target_node = repo_target.as_ref().and_then(|(t_file, t_scope)| {
                    (traversal != CallTraversal::File || t_file == file)
                        .then(|| NodeId::symbol_in(interner, t_file, t_scope))
                });
                if let Some(ref dest) = target_node {
                    let src = inv.caller_scope.as_deref().map_or_else(
                        || NodeId::file_in(interner, file),
                        |s| NodeId::symbol_in(interner, file, s),
                    );
                    edges.push((src, dest.clone(), EdgeKind::Call));
                }
                sites.push(ResolvedCallSite {
                    file: file.clone(),
                    caller: inv.caller_scope.clone(),
                    caller_id: None,
                    line: inv.line,
                    offset: inv.start_byte as u32,
                    invocation: InvocationKind::Call,
                    source_callee: inv.source_callee.clone(),
                    target,
                    alternatives: Vec::new(),
                    returned_from: Vec::new(),
                    typed_from: Vec::new(),
                    returned_member_from: Vec::new(),
                    target_node,
                });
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
                receiver_type_path,
                is_self,
                method,
            } => {
                let type_segs = if *is_self {
                    inv.impl_type
                        .as_deref()
                        .map(|t| t.split("::").map(str::to_string).collect())
                } else if let Some(ident) = receiver_ident.as_deref() {
                    lookup_local(parsed, inv.block_id, ident, inv.start_byte).and_then(|b| match &b
                        .kind
                    {
                        RustLocalKind::Value { type_path } => type_path.clone(),
                        RustLocalKind::LocalFn { .. } => None,
                    })
                } else {
                    receiver_type_path.clone()
                };
                let Some(mut segs) = type_segs else {
                    return (ResolvedCallTarget::Unknown, None);
                };
                segs.push(method.clone());
                self.resolve_path(file, &inv.mod_path, inv.block_id, &segs, false, 16)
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
