use super::resolve_helpers::{split_ns_export, TargetPair};
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::{
    dotnet_file_scope, CallTraversal, Edge, EdgeKind, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::fx::{fx_map, FxHashMap};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) struct CSharpInvocationOutput {
    pub edges: Vec<Edge>,
    pub callable_nodes: Vec<NodeId>,
    pub call_sites: Vec<ResolvedCallSite>,
}

pub(crate) fn resolve_dotnet_invocations(
    facts: &DotnetFactMap,
    traversal: CallTraversal,
    interner: &PathInterner,
) -> CSharpInvocationOutput {
    let mut decls_by_fq: FxHashMap<String, Vec<(PathBuf, String)>> = fx_map();
    let mut types_by_fq: FxHashMap<String, Vec<PathBuf>> = fx_map();
    for (path, file) in &facts.files {
        for decl in &file.invocations.decls {
            decls_by_fq
                .entry(decl.canonical_scope.clone())
                .or_default()
                .push((path.clone(), decl.canonical_scope.clone()));
        }
        for (ns, ty) in &file.invocations.type_decls {
            let fq = ns
                .as_ref()
                .map_or_else(|| ty.clone(), |ns| format!("{ns}.{ty}"));
            types_by_fq.entry(fq).or_default().push(path.clone());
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
        let allowed_projects = dotnet_file_scope(facts, file);
        let ctx = FileResolveCtx {
            facts,
            file,
            allowed_projects: &allowed_projects,
            decls_by_fq: &decls_by_fq,
            types_by_fq: &types_by_fq,
        };
        for inv in &file.invocations.invocations {
            let (target, repo_target) = if inv.in_error_node {
                (ResolvedCallTarget::Unknown, None)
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
                invocation: inv.invocation_kind,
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
    CSharpInvocationOutput {
        edges,
        callable_nodes,
        call_sites,
    }
}

pub(super) struct FileResolveCtx<'a> {
    pub(super) facts: &'a DotnetFactMap,
    pub(super) file: &'a DotnetFileFacts,
    pub(super) allowed_projects: &'a BTreeSet<PathBuf>,
    pub(super) decls_by_fq: &'a FxHashMap<String, Vec<(PathBuf, String)>>,
    pub(super) types_by_fq: &'a FxHashMap<String, Vec<PathBuf>>,
}

impl FileResolveCtx<'_> {
    pub(super) fn lookup_repo_decl(&self, fq: &str) -> Option<TargetPair> {
        let visible: Vec<&(PathBuf, String)> = self
            .decls_by_fq
            .get(fq)?
            .iter()
            .filter(|(f, _)| self.is_visible(f))
            .collect();
        if let [(target_file, scope)] = visible.as_slice() {
            Some(self.repo_target(target_file, scope))
        } else {
            None
        }
    }

    pub(super) fn is_visible(&self, target: &Path) -> bool {
        target == self.file.path.as_path()
            || self
                .facts
                .files
                .get(target)
                .and_then(|f| f.project.as_ref())
                .is_some_and(|p| self.allowed_projects.contains(p))
    }

    pub(super) fn repo_target(&self, target_file: &Path, scope: &str) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if target_file == self.file.path.as_path() {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: target_file.to_path_buf(),
                    scope: scope.to_string(),
                },
                Some(pair),
            )
        } else {
            let (specifier, export_path) = split_ns_export(scope);
            (
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: Some(pair.clone()),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
