use super::resolve_helpers::{split_ns_export, RepoDeclLookup, TargetPair};
use super::types::CSharpLocalBinding;
use crate::codebase::analysis_session::PathInterner;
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
    let mut decls_by_fq: FxHashMap<String, Vec<(PathBuf, String, usize)>> = fx_map();
    let mut types_by_fq: FxHashMap<String, Vec<PathBuf>> = fx_map();
    for (path, file) in &facts.files {
        for decl in &file.invocations.decls {
            decls_by_fq
                .entry(decl.base_scope.clone())
                .or_default()
                .push((path.clone(), decl.canonical_scope.clone(), decl.type_arity));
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
            let (target, repo_target) = if inv.in_error_node {
                (ResolvedCallTarget::Unknown, None)
            } else {
                ctx.resolve(inv)
            };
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
        edges,
        callable_nodes,
        call_sites,
    }
}

pub(super) struct FileResolveCtx<'a> {
    pub(super) facts: &'a DotnetFactMap,
    pub(super) file: &'a DotnetFileFacts,
    pub(super) allowed_projects: &'a BTreeSet<PathBuf>,
    pub(super) decls_by_fq: &'a FxHashMap<String, Vec<(PathBuf, String, usize)>>,
    pub(super) types_by_fq: &'a FxHashMap<String, Vec<PathBuf>>,
    pub(super) locals_index: &'a ScopedBindingIndex<'a, CSharpLocalBinding>,
}

impl FileResolveCtx<'_> {
    pub(super) fn lookup_repo_decl(&self, fq: &str, type_arity: usize) -> RepoDeclLookup {
        let Some(entries) = self.decls_by_fq.get(fq) else {
            return RepoDeclLookup::NotFound;
        };
        let visible: Vec<&(PathBuf, String, usize)> = entries
            .iter()
            .filter(|(f, _, _)| self.is_visible(f))
            .collect();
        if visible.is_empty() {
            return RepoDeclLookup::NotFound;
        }
        let exact: Vec<&(PathBuf, String, usize)> = visible
            .iter()
            .copied()
            .filter(|(_, _, arity)| *arity == type_arity)
            .collect();
        match exact.as_slice() {
            [(target_file, scope, _)] => {
                RepoDeclLookup::Found(self.repo_target(target_file, scope))
            }
            [] if type_arity == 0 => match visible.as_slice() {
                [(target_file, scope, _)] => {
                    RepoDeclLookup::Found(self.repo_target(target_file, scope))
                }
                _ => RepoDeclLookup::Ambiguous,
            },
            [] => RepoDeclLookup::NotFound,
            _ => RepoDeclLookup::Ambiguous,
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
