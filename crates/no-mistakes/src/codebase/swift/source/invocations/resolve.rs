use super::resolve_helpers::{
    repo_target, visible_swift_targets, SwiftDeclIndex, SwiftLookup, SwiftTypeIndex,
};
use super::types::{SwiftLocalBinding, SwiftTypeAlias};
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput, ScopedBindingIndex,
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
        let locals_index = ScopedBindingIndex::build(&file.invocations.locals, |b| {
            Some((b.block_id, b.name.as_str()))
        });
        let typealiases_index = ScopedBindingIndex::build(&file.invocations.typealiases, |t| {
            Some((t.block_id, t.alias.as_str()))
        });
        let ctx = FileResolveCtx {
            file,
            visible_targets: &visible_targets,
            decls_by_target: &decls_by_target,
            types_by_target: &types_by_target,
            locals_index: &locals_index,
            typealiases_index: &typealiases_index,
        };
        for inv in &file.invocations.invocations {
            let (target, repo_target, kind) = if inv.in_error_node {
                (ResolvedCallTarget::Unknown, None, InvocationKind::Call)
            } else {
                ctx.resolve(inv)
            };
            push_native_call_site(
                NativeCallSiteInput {
                    file: file_path,
                    caller: inv.caller_scope.clone(),
                    line: inv.line,
                    offset: inv.start_byte as u32,
                    invocation: kind,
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
    pub(super) locals_index: &'a ScopedBindingIndex<'a, SwiftLocalBinding>,
    pub(super) typealiases_index: &'a ScopedBindingIndex<'a, SwiftTypeAlias>,
}

impl FileResolveCtx<'_> {
    pub(super) fn lookup_visible_decl(&self, scope: &str, kind: InvocationKind) -> SwiftLookup {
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
        match matches.as_slice() {
            [] => SwiftLookup::NotFound,
            [(target_file, target_name, s)] => SwiftLookup::Found(repo_target(
                &self.file.path,
                target_file,
                *target_name,
                s,
                kind,
            )),
            _ => SwiftLookup::Ambiguous,
        }
    }

    pub(super) fn lookup_visible_type(&self, ty: &str) -> SwiftLookup {
        match self.lookup_visible_decl(&format!("{ty}.init"), InvocationKind::Construct) {
            SwiftLookup::Found(found) => return SwiftLookup::Found(found),
            SwiftLookup::Ambiguous => return SwiftLookup::Ambiguous,
            SwiftLookup::NotFound => {}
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
        if self.file.target.is_none() {
            if let Some(files) = self.types_by_target.get(&(None, ty.to_string())) {
                for f in files {
                    matches.push((f, None));
                }
            }
        }
        match matches.as_slice() {
            [] => SwiftLookup::NotFound,
            [(target_file, target_name)] => SwiftLookup::Found(repo_target(
                &self.file.path,
                target_file,
                *target_name,
                ty,
                InvocationKind::Construct,
            )),
            _ => SwiftLookup::Ambiguous,
        }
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
