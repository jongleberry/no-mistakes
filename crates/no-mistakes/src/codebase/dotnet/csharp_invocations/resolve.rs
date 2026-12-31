use super::resolve_helpers::{split_ns_export, TargetPair};
use super::types::CSharpLocalBinding;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    dotnet_file_scope, CallTraversal, Edge, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput, ScopedBindingIndex,
};
use crate::fx::{fx_map, FxHashMap};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct CSharpInvocationOutput {
    /// Analyzed files and the first read failure in each project closure.
    pub files: FxHashMap<PathBuf, Option<PathBuf>>,
    pub unknowns: FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind, usize), &'static str>>,
    pub edges: Vec<Edge>,
    pub callable_nodes: Vec<NodeId>,
    pub call_sites: Vec<ResolvedCallSite>,
}

pub(crate) fn resolve_dotnet_invocations(
    facts: &DotnetFactMap,
    traversal: CallTraversal,
    interner: &PathInterner,
) -> CSharpInvocationOutput {
    let mut files = fx_map();
    let mut failures: FxHashMap<_, _> = facts
        .failed_projects
        .iter()
        .map(|path| (path, path))
        .collect();
    if !facts.unread_files.is_empty() {
        for (path, project) in &facts.projects {
            if let Some(unread) = project
                .compile_files
                .iter()
                .find(|file| facts.unread_files.contains(*file))
            {
                failures.insert(path, unread);
            }
        }
    }
    let mut unknowns =
        FxHashMap::<PathBuf, FxHashMap<(u32, InvocationKind, usize), &'static str>>::default();
    let mut decls_by_fq: FxHashMap<String, Vec<super::overload::Candidate<'_>>> = fx_map();
    let mut types_by_fq: FxHashMap<String, Vec<PathBuf>> = fx_map();
    for (path, file) in &facts.files {
        for decl in &file.invocations.decls {
            decls_by_fq
                .entry(decl.base_scope.clone())
                .or_default()
                .push((path, decl));
        }
        for fq in &file.invocations.type_decls {
            types_by_fq
                .entry(fq.clone())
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
        let allowed_projects = dotnet_file_scope(facts, file);
        let failure = allowed_projects
            .iter()
            .find_map(|project| failures.get(project).copied());
        files.insert(file_path.clone(), failure.cloned());
        let locals_index = ScopedBindingIndex::build(&file.invocations.locals, |b| {
            Some((b.block_id, b.name.as_str()))
        });
        let ctx = FileResolveCtx {
            facts,
            file,
            allowed_projects: &allowed_projects,
            decls_by_fq: &decls_by_fq,
            types_by_fq: &types_by_fq,
            locals_index: &locals_index,
        };
        for inv in &file.invocations.invocations {
            let result = if inv.in_error_node {
                Err("syntax recovery overlaps the call")
            } else if inv.conditional {
                Err("call depends on build symbols")
            } else {
                ctx.resolve(inv)
            };
            let (target, repo_target) = result.unwrap_or_else(|reason| {
                unknowns.entry(file_path.clone()).or_default().insert(
                    (
                        inv.start_byte as u32,
                        inv.invocation_kind,
                        inv.source_callee.len(),
                    ),
                    reason,
                );
                (ResolvedCallTarget::Unknown, None)
            });
            push_native_call_site(
                NativeCallSiteInput {
                    file: file_path,
                    caller: inv.caller_scope.clone(),
                    line: inv.line,
                    offset: inv.start_byte as u32,
                    invocation: inv.invocation_kind,
                    source_callee: inv.source_callee.clone(),
                    target,
                    repo_target,
                },
                traversal,
                interner,
                &mut edges,
                &mut call_sites,
            );
        }
    }
    CSharpInvocationOutput {
        files,
        unknowns,
        edges,
        callable_nodes,
        call_sites,
    }
}

pub(super) struct FileResolveCtx<'a> {
    pub(super) facts: &'a DotnetFactMap,
    pub(super) file: &'a DotnetFileFacts,
    pub(super) allowed_projects: &'a BTreeSet<PathBuf>,
    pub(super) decls_by_fq: &'a FxHashMap<String, Vec<super::overload::Candidate<'a>>>,
    pub(super) types_by_fq: &'a FxHashMap<String, Vec<PathBuf>>,
    pub(super) locals_index: &'a ScopedBindingIndex<'a, CSharpLocalBinding>,
}

impl FileResolveCtx<'_> {
    pub(super) fn is_visible(&self, target: &Path, name: &str) -> bool {
        if target == self.file.path {
            return true;
        }
        let Some(other) = self.facts.files.get(target) else {
            return false;
        };
        // A file-local type also hides ordinary types of the same name here.
        let local = |file: &DotnetFileFacts| {
            file.invocations.file_local_types.iter().any(|ty| {
                name == ty
                    || name
                        .strip_prefix(ty)
                        .is_some_and(|rest| rest.starts_with('.'))
            })
        };
        !local(self.file)
            && !local(other)
            && other
                .project
                .as_ref()
                .is_some_and(|p| self.allowed_projects.contains(p))
    }

    pub(super) fn repo_target(&self, target_file: &Path, scope: &str) -> TargetPair {
        let pair = (target_file.to_path_buf(), scope.to_string());
        if target_file == self.file.path.as_path() {
            (
                ResolvedCallTarget::RepositoryFunction {
                    file: Arc::from(target_file),
                    scope: Arc::from(scope),
                },
                Some(pair),
            )
        } else {
            let (specifier, export_path) = split_ns_export(scope);
            (
                ResolvedCallTarget::ModuleExport {
                    specifier: Arc::from(specifier),
                    export_path: Arc::from(export_path),
                    repository_target: Some(Box::new((Arc::from(target_file), Arc::from(scope)))),
                    callable_id: None,
                },
                Some(pair),
            )
        }
    }
}
