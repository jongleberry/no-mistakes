use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, NodeId, ResolvedCallSite, ResolvedCallTarget, ResolvedCallTargets,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_rules_queues::call_graph::{
    CallCandidateRef, CallSiteView, CallTargetKind, KnownTargetRef, SymbolNodeRef,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::TransactionFileFacts;
use no_mistakes_rules_queues::queue_rate_limit_error_delay::host::RateLimitFileFacts;
use no_mistakes_ts_facts::extract::InvocationKind;
use std::path::Path;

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
        &self.alternatives
    }

    fn has_unknown_target(&self) -> bool {
        self.has_unknown_target()
    }

    fn targets(&self) -> Self::TargetsIter<'_> {
        ResolvedSiteTargetsIter(self.targets())
    }

    fn returned_from(&self) -> &[(String, String)] {
        &self.returned_from
    }

    fn typed_from(&self) -> &[(String, String)] {
        &self.typed_from
    }

    fn returned_member_from(&self) -> &[(String, String, String)] {
        &self.returned_member_from
    }
}

pub(super) fn transaction_file_facts(facts: &TsFileFacts) -> TransactionFileFacts<'_> {
    TransactionFileFacts {
        value_flow: &facts.value_flow,
        imported_bindings: &facts.imported_bindings,
        exported_bindings: &facts.exported_bindings,
        star_reexport_specifiers: &facts.star_reexport_specifiers,
        callable_bindings: &facts.callable_bindings,
        callable_binding_declared_at: &facts.callable_binding_declared_at,
        callable_scope_ids: &facts.callable_scope_ids,
        exported_functions: &facts.exported_functions,
        class_scopes: &facts.class_scopes,
        builtin_receiver_calls: &facts.builtin_receiver_calls,
        builtin_callback_calls: &facts.builtin_callback_calls,
        symbol_references: facts.symbol_references(),
    }
}

pub(super) fn rate_limit_file_facts(facts: &TsFileFacts) -> RateLimitFileFacts<'_> {
    RateLimitFileFacts {
        parse_error: facts.parse_error.as_deref(),
        operational_error: facts.operational_error.as_deref(),
        fatal_parse_error: facts.fatal_parse_error,
        imported_bindings: &facts.imported_bindings,
        module_bindings: facts.module_bindings.as_deref(),
    }
}
