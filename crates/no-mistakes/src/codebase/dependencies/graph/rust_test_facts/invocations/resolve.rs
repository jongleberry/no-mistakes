use super::resolve_globs::{build_glob_use_index, GlobUseIndex};
use super::resolve_helpers::{lookup_local, ParentModMap};
use super::types::{
    RustCallKind, RustFileInvocations, RustInvocation, RustLocalBinding, RustLocalKind,
    RustUseBinding,
};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, PathInterner, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput, ScopedBindingIndex,
};
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};

pub(super) struct RustCallIndex<'a> {
    pub files: &'a FxHashMap<PathBuf, RustFileInvocations>,
    pub file_crate: FxHashMap<PathBuf, (String, PathBuf)>,
    pub crate_roots: FxHashMap<String, Option<PathBuf>>,
    pub child_mod_files: FxHashMap<(PathBuf, Vec<String>, String), PathBuf>,
    pub parent_mod_files: ParentModMap,
    pub locals_by_file: FxHashMap<&'a Path, ScopedBindingIndex<'a, RustLocalBinding>>,
    pub uses_by_file: FxHashMap<&'a Path, ScopedBindingIndex<'a, RustUseBinding>>,
    pub glob_uses_by_file: FxHashMap<&'a Path, GlobUseIndex<'a>>,
}

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

impl<'a> RustCallIndex<'a> {
    pub(super) fn new(
        files: &'a FxHashMap<PathBuf, RustFileInvocations>,
        file_crate: FxHashMap<PathBuf, (String, PathBuf)>,
        crate_roots: FxHashMap<String, Option<PathBuf>>,
        child_mod_files: FxHashMap<(PathBuf, Vec<String>, String), PathBuf>,
        parent_mod_files: ParentModMap,
    ) -> Self {
        let mut locals_by_file = fx_map();
        let mut uses_by_file = fx_map();
        let mut glob_uses_by_file = fx_map();
        for (path, parsed) in files {
            locals_by_file.insert(
                path.as_path(),
                ScopedBindingIndex::build(&parsed.locals, |b| Some((b.block_id, b.name.as_str()))),
            );
            uses_by_file.insert(
                path.as_path(),
                ScopedBindingIndex::build(&parsed.uses, |u| {
                    (!u.is_glob).then_some((u.block_id, u.alias.as_str()))
                }),
            );
            glob_uses_by_file.insert(path.as_path(), build_glob_use_index(parsed));
        }
        Self {
            files,
            file_crate,
            crate_roots,
            child_mod_files,
            parent_mod_files,
            locals_by_file,
            uses_by_file,
            glob_uses_by_file,
        }
    }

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
                if !*absolute && segments.first().map(String::as_str) == Some("Self") {
                    if !inv.impl_type_is_concrete {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    let Some(impl_type) = inv.impl_type.as_deref() else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    let mut self_segments: Vec<String> =
                        impl_type.split("::").map(str::to_string).collect();
                    self_segments.extend_from_slice(&segments[1..]);
                    return self.resolve_path(
                        file,
                        &inv.mod_path,
                        inv.block_id,
                        &self_segments,
                        false,
                        16,
                    );
                }
                if !*absolute && segments.len() == 1 {
                    if let Some(local) = self.locals_by_file.get(file).and_then(|idx| {
                        lookup_local(parsed, idx, inv.block_id, &segments[0], inv.start_byte)
                    }) {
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
                    let Some(binding) = self.locals_by_file.get(file).and_then(|idx| {
                        lookup_local(parsed, idx, inv.block_id, ident, inv.start_byte)
                    }) else {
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
                let concrete_impl_type = inv
                    .impl_type_is_concrete
                    .then_some(inv.impl_type.as_deref())
                    .flatten();
                self.resolve_method_on_type_ref(
                    file,
                    &inv.mod_path,
                    lookup_block,
                    type_ref,
                    method,
                    concrete_impl_type,
                )
            }
            RustCallKind::Unknown => (ResolvedCallTarget::Unknown, None),
        }
    }
}
