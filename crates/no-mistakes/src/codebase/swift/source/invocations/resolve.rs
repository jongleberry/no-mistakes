use super::index::Index;
use super::types::{SwiftInvocation, SwiftLocalBinding, SwiftLookup, SwiftTypeAlias};
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::lang_frontends::native_syntax_gaps::{
    push_native_call_site, NativeCallSiteInput, ScopedBindingIndex,
};
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};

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
    let index = Index::new(facts);
    let (mut edges, mut callable_nodes, mut call_sites) = (Vec::new(), Vec::new(), Vec::new());
    for (file_path, file) in &facts.files {
        for decl in &file.invocations.decls {
            callable_nodes.push(NodeId::symbol_in(
                interner,
                file_path,
                &decl.canonical_scope,
            ));
        }
        let contexts: Vec<_> = index
            .modules
            .owners(file)
            .iter()
            .map(|&id| index.modules.visible(file, id))
            .collect();
        let Some((first, rest)) = contexts.split_first() else {
            continue;
        };
        let locals_index = ScopedBindingIndex::build(&file.invocations.locals, |b| {
            Some((b.block_id, b.name.as_str()))
        });
        let typealiases_index = ScopedBindingIndex::build(&file.invocations.typealiases, |t| {
            Some((t.block_id, t.alias.as_str()))
        });
        for inv in &file.invocations.invocations {
            let resolve = |visible_targets: &[usize]| {
                FileResolveCtx {
                    file,
                    visible_targets,
                    index: &index,
                    locals_index: &locals_index,
                    typealiases_index: &typealiases_index,
                    inv,
                }
                .resolve(inv)
            };
            let (target, repo_target, kind) = if inv.in_error_node {
                (ResolvedCallTarget::Unknown, None, InvocationKind::Call)
            } else {
                rest.iter()
                    .map(|ids| resolve(ids))
                    .fold(resolve(first), consensus)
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
    pub(super) visible_targets: &'a [usize],
    pub(super) index: &'a Index<'a>,
    pub(super) inv: &'a SwiftInvocation,
    pub(super) locals_index: &'a ScopedBindingIndex<'a, SwiftLocalBinding>,
    pub(super) typealiases_index: &'a ScopedBindingIndex<'a, SwiftTypeAlias>,
}

impl FileResolveCtx<'_> {
    pub(super) fn lookup_visible_decl(&self, scope: &str, kind: InvocationKind) -> SwiftLookup {
        self.lookup(&self.for_symbol(scope), scope, kind)
    }

    pub(super) fn for_symbol(&self, scope: &str) -> std::borrow::Cow<'_, [usize]> {
        self.index
            .modules
            .for_symbol(self.file, self.visible_targets, scope)
    }

    pub(super) fn property(&self, name: &str) -> Option<Option<&(usize, String)>> {
        let owner = self.inv.owner_type.as_deref()?;
        let id = self
            .index
            .file_type_owner(self.file, self.visible_targets, owner)?;
        let values = self.index.properties.get(&id)?.get(owner)?.get(name)?;
        let mut visible = values
            .iter()
            .filter(|(id, _)| self.visible_targets.contains(id));
        let (_, binding) = visible.next()?;
        Some(if visible.next().is_none() {
            binding.as_ref()
        } else {
            None
        })
    }

    pub(super) fn property_target(
        &self,
        name: &str,
        member: &str,
        kind: InvocationKind,
    ) -> Option<super::types::TargetPair> {
        let binding = self.property(name)?;
        let target = binding.and_then(|(id, ty)| {
            match self.lookup(&[*id], &format!("{ty}.{member}"), kind) {
                super::types::SwiftLookup::Found(pair) => Some(pair),
                _ => None,
            }
        });
        Some(target.unwrap_or((ResolvedCallTarget::Unknown, None, kind)))
    }

    pub(super) fn is_ambiguous_local_fn(&self, block_id: usize, name: &str) -> bool {
        self.locals_index.count_in_block(block_id, name, |b| {
            matches!(b.kind, super::types::SwiftLocalKind::LocalFn { .. })
        }) > 1
    }

    pub(super) fn is_module_name(&self, name: &str) -> bool {
        self.visible_targets
            .iter()
            .any(|&t| self.index.modules.name(t) == name)
            || self
                .file
                .invocations
                .whole_module_imports
                .iter()
                .any(|imp| imp == name)
            || self
                .file
                .invocations
                .scoped_imports
                .iter()
                .any(|si| si.module == name)
    }
}

// Shared sources have one graph site. When the target label varies but the
// repository destination agrees, retain the edge without choosing a label.
fn consensus(
    mut first: super::types::TargetPair,
    other: super::types::TargetPair,
) -> super::types::TargetPair {
    if first == other {
        return first;
    }
    if first.2 == other.2 && first.1 == other.1 {
        if let Some((file, scope)) = &first.1 {
            first.0 = ResolvedCallTarget::RepositoryFunction {
                file: std::sync::Arc::from(file.as_path()),
                scope: std::sync::Arc::from(scope.as_str()),
            };
            return first;
        }
    }
    (ResolvedCallTarget::Unknown, None, first.2)
}
