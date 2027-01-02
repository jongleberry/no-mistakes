use super::resolve_helpers::lookup_local;
use super::resolve_index::RustCallIndex;
use super::resolve_target::with_candidate_nodes;
use super::types::{RustCallKind, RustFileInvocations, RustInvocation, RustLocalKind};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, PathInterner, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

impl ResolvedCallSite {
    /// Why a Rust occurrence cannot be resolved. External exports are known
    /// non-matches for policies targeting repository declarations.
    /// File-only traversal can omit a node even for a proven declaration.
    pub fn rust_unresolved_reason(&self) -> Option<&'static str> {
        match &self.target {
            ResolvedCallTarget::RepositoryFunction { .. }
            | ResolvedCallTarget::ModuleExport { .. } => None,
            ResolvedCallTarget::Alternatives(_) => {
                Some("Rust call has ambiguous candidate declarations")
            }
            ResolvedCallTarget::Unknown | ResolvedCallTarget::Global { .. } => {
                Some("Rust callee binding or receiver type could not be proven")
            }
        }
    }
}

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
                // A local trait can supply a receiver method, and even a
                // fully qualified trait path can dispatch to a local impl.
                let target = match target {
                    ResolvedCallTarget::ModuleExport {
                        repository_target: None,
                        ref export_path,
                        ..
                    } if matches!(inv.kind, RustCallKind::Method { .. })
                        || self.may_dispatch_locally(export_path) =>
                    {
                        ResolvedCallTarget::Unknown
                    }
                    target => target,
                };
                let target = with_candidate_nodes(target, file, traversal, interner);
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
                        inv.impl_block,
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
                                    file: Arc::from(file),
                                    scope: Arc::from(canonical_scope.as_str()),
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
                    if !inv.impl_type_is_concrete {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    let Some(mut segs) = inv
                        .impl_type
                        .as_deref()
                        .map(|t| t.split("::").map(str::to_string).collect::<Vec<_>>())
                    else {
                        return (ResolvedCallTarget::Unknown, None);
                    };
                    segs.push(method.clone());
                    return self.resolve_path(
                        file,
                        &inv.mod_path,
                        inv.impl_block,
                        &segs,
                        false,
                        16,
                    );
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
                    concrete_impl_type.map(|ty| (ty, inv.impl_block)),
                )
            }
            RustCallKind::Unknown => (ResolvedCallTarget::Unknown, None),
        }
    }
}
