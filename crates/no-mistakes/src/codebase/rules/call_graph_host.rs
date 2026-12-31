use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, NodeId, ResolvedCallSite, ResolvedCallTarget, ResolvedCallTargets,
};
use no_mistakes_rule_kernel::call_graph::{
    CallCandidateRef, CallSiteView, CallTargetKind, KnownTargetRef, SymbolNodeRef,
};
use no_mistakes_ts_facts::extract::InvocationKind;
use std::path::Path;
use std::sync::Arc;

pub struct ResolvedSiteTargetsIter<'a>(ResolvedCallTargets<'a>);

impl<'a> Iterator for ResolvedSiteTargetsIter<'a> {
    type Item = CallCandidateRef<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|candidate| CallCandidateRef {
            target: match candidate.target {
                KnownCallTargetRef::Global { name } => KnownTargetRef::Global { name },
                KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    repository_target,
                    callable_id,
                } => KnownTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    repository_target,
                    callable_id,
                },
                KnownCallTargetRef::RepositoryFunction { file, scope } => {
                    KnownTargetRef::RepositoryFunction { file, scope }
                }
            },
            symbol_node: candidate.node.and_then(symbol_node_ref),
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for ResolvedSiteTargetsIter<'_> {}

fn symbol_node_ref(node: &NodeId) -> Option<SymbolNodeRef<'_>> {
    match node {
        NodeId::Symbol {
            file,
            symbol,
            callable_id,
        } => Some(SymbolNodeRef {
            file: file.as_ref(),
            scope: symbol.as_ref(),
            callable_id: *callable_id,
        }),
        _ => None,
    }
}

impl CallSiteView for ResolvedCallSite {
    type TargetsIter<'a> = ResolvedSiteTargetsIter<'a>;

    fn file(&self) -> &Path {
        &self.file
    }

    fn caller_id(&self) -> Option<crate::codebase::dependencies::extract::CallableId> {
        self.caller_id
    }

    fn line(&self) -> u32 {
        self.line
    }

    fn offset(&self) -> u32 {
        self.offset
    }

    fn invocation(&self) -> InvocationKind {
        self.invocation
    }

    fn source_callee(&self) -> &str {
        &self.source_callee
    }

    fn target_kind(&self) -> CallTargetKind<'_> {
        match &self.target {
            ResolvedCallTarget::Global { name } => CallTargetKind::Global { name },
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                ..
            } => CallTargetKind::ModuleExport {
                specifier,
                export_path,
            },
            ResolvedCallTarget::RepositoryFunction { file, scope } => {
                CallTargetKind::RepositoryFunction { file, scope }
            }
            ResolvedCallTarget::Alternatives(_) => CallTargetKind::Alternatives,
            ResolvedCallTarget::Unknown => CallTargetKind::Unknown,
        }
    }

    fn alternatives(&self) -> &[Self] {
        self.alternatives()
    }

    fn has_unknown_target(&self) -> bool {
        self.has_unknown_target()
    }

    fn targets(&self) -> Self::TargetsIter<'_> {
        ResolvedSiteTargetsIter(self.targets())
    }

    fn returned_from(&self) -> &[(Arc<str>, Arc<str>)] {
        self.returned_from()
    }

    fn typed_from(&self) -> &[(Arc<str>, Arc<str>)] {
        self.typed_from()
    }

    fn returned_member_from(&self) -> &[(Arc<str>, Arc<str>, Arc<str>)] {
        self.returned_member_from()
    }
}
