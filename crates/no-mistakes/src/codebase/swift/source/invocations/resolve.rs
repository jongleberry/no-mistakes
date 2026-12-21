use super::resolve_helpers::{
    repo_target, visible_swift_targets, SwiftDeclIndex, SwiftTypeIndex, TargetPair,
};
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, EdgeKind, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::fx_map;

pub(crate) struct SwiftInvocationOutput {
    pub edges: Vec<Edge>,
    pub callable_nodes: Vec<NodeId>,
    pub call_sites: Vec<ResolvedCallSite>,
}

pub(crate) fn resolve_swift_invocations(
    facts: &SwiftFactMap,
    traversal: CallTraversal,
    interner: &PathInterner,
) -> SwiftInvocationOutput {
    let (mut decls_by_target, mut types_by_target): (SwiftDeclIndex, SwiftTypeIndex) =
        (fx_map(), fx_map());
    for (path, file) in &facts.files {
        for decl in &file.invocations.decls {
            decls_by_target
                .entry((file.target.clone(), decl.canonical_scope.clone()))
                .or_default()
                .push((path.clone(), decl.canonical_scope.clone()));
        }
        for ty in &file.invocations.type_decls {
            types_by_target
                .entry((file.target.clone(), ty.clone()))
                .or_default()
                .push(path.clone());
        }
    }
    let (mut edges, mut callable_nodes, mut call_sites) = (Vec::new(), Vec::new(), Vec::new());
    for (file_path, file) in &facts.files {
        for decl in &file.invocations.decls {
            callable_nodes.push(NodeId::symbol_in(
                interner,
                file_path,
                &decl.canonical_scope,
            ));
        }
        let visible_targets = visible_swift_targets(facts, file);
        let ctx = FileResolveCtx {
            file,
            visible_targets: &visible_targets,
            decls_by_target: &decls_by_target,
            types_by_target: &types_by_target,
        };
        for inv in &file.invocations.invocations {
            let (target, repo_target, kind) = if inv.in_error_node {
                (ResolvedCallTarget::Unknown, None, InvocationKind::Call)
            } else {
                ctx.resolve(inv)
            };
            let target_node = repo_target.as_ref().and_then(|(t_file, t_scope)| {
                (traversal != CallTraversal::File || t_file == file_path)
                    .then(|| NodeId::symbol_in(interner, t_file, t_scope))
            });
            if let Some(ref dest) = target_node {
                let src = inv.caller_scope.as_deref().map_or_else(
                    || NodeId::file_in(interner, file_path),
                    |s| NodeId::symbol_in(interner, file_path, s),
                );
                edges.push((src, dest.clone(), EdgeKind::Call));
            }
            call_sites.push(ResolvedCallSite {
                file: file_path.clone(),
                caller: inv.caller_scope.clone(),
                caller_id: None,
                line: inv.line,
                offset: inv.start_byte as u32,
                invocation: kind,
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
    SwiftInvocationOutput {
        edges,
        callable_nodes,
        call_sites,
    }
}

pub(super) struct FileResolveCtx<'a> {
    pub(super) file: &'a SwiftFileFacts,
    pub(super) visible_targets: &'a [String],
    pub(super) decls_by_target: &'a SwiftDeclIndex,
    pub(super) types_by_target: &'a SwiftTypeIndex,
}

impl FileResolveCtx<'_> {
    pub(super) fn lookup_visible_decl(
        &self,
        scope: &str,
        kind: InvocationKind,
    ) -> Option<TargetPair> {
        let mut matches = Vec::new();
        for target in self.visible_targets {
            if let Some(cands) = self
                .decls_by_target
                .get(&(Some(target.clone()), scope.to_string()))
            {
                for (f, s) in cands {
                    matches.push((f, Some(target.as_str()), s));
                }
            }
        }
        if self.file.target.is_none() {
            if let Some(cands) = self.decls_by_target.get(&(None, scope.to_string())) {
                for (f, s) in cands {
                    matches.push((f, None, s));
                }
            }
        }
        if let [(target_file, target_name, s)] = matches.as_slice() {
            return Some(repo_target(
                &self.file.path,
                target_file,
                *target_name,
                s,
                kind,
            ));
        }
        None
    }

    pub(super) fn lookup_visible_type(&self, ty: &str) -> Option<TargetPair> {
        if let Some(found) =
            self.lookup_visible_decl(&format!("{ty}.init"), InvocationKind::Construct)
        {
            return Some(found);
        }
        let mut matches = Vec::new();
        for target in self.visible_targets {
            if let Some(files) = self
                .types_by_target
                .get(&(Some(target.clone()), ty.to_string()))
            {
                for f in files {
                    matches.push((f, Some(target.as_str())));
                }
            }
        }
        if let [(target_file, target_name)] = matches.as_slice() {
            return Some(repo_target(
                &self.file.path,
                target_file,
                *target_name,
                ty,
                InvocationKind::Construct,
            ));
        }
        None
    }

    pub(super) fn is_module_name(&self, name: &str) -> bool {
        self.visible_targets.iter().any(|t| t == name)
            || self.file.imports.iter().any(|imp| imp == name)
            || self
                .file
                .invocations
                .scoped_imports
                .iter()
                .any(|si| si.module == name)
    }
}
