use super::types::CSharpLocalBinding;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput, ScopedBindingIndex,
};
use crate::fx::{fx_map, FxHashMap};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
    let mut globals = fx_map();
    let empty = super::imports::Imports::default();
    let (mut edges, mut callable_nodes, mut call_sites) =
        (Vec::new(), Vec::new(), Vec::<ResolvedCallSite>::new());
    for (file_path, file) in &facts.files {
        for decl in &file.invocations.decls {
            callable_nodes.push(NodeId::symbol_in(
                interner,
                file_path,
                &decl.canonical_scope,
            ));
        }
        let locals_index = ScopedBindingIndex::build(&file.invocations.locals, |b| {
            Some((b.block_id, b.name.as_str()))
        });
        let start = call_sites.len();
        let mut failure = None;
        for source in file.contexts(facts) {
            let allowed_projects = source.scope(facts);
            failure = failure.or_else(|| {
                allowed_projects
                    .iter()
                    .find_map(|project| failures.get(project).copied())
            });
            let imports = match source.project {
                Some(project) if source.linked => &*globals
                    .entry(project)
                    .or_insert_with(|| super::imports::Imports::collect(facts, project)),
                _ => &empty,
            };
            let ctx = FileResolveCtx {
                source,
                imports,
                facts,
                file,
                allowed_projects: &allowed_projects,
                decls_by_fq: &decls_by_fq,
                types_by_fq: &types_by_fq,
                locals_index: &locals_index,
            };
            for (index, inv) in file.invocations.invocations.iter().enumerate() {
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
                let slot = start + index;
                if slot < call_sites.len() && call_sites[slot].target == target {
                    continue;
                }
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
                if slot + 1 < call_sites.len() {
                    let other = call_sites.pop().expect("just pushed");
                    call_sites[slot].merge_compilation(interner, &other);
                }
            }
        }
        files.insert(file_path.clone(), failure.cloned());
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
    pub(super) source: super::compilations::Compilation<'a>,
    pub(super) imports: &'a super::imports::Imports<'a>,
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
                .compilations(self.facts)
                .any(|p| self.allowed_projects.contains(p))
    }
}
