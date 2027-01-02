use super::complete_single_dispatch_target;
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::{
    KnownCallTarget, NodeId, ResolvedCallAlternatives, ResolvedCallCandidate, ResolvedCallSite,
    ResolvedCallTarget,
};
use std::path::Path;

fn dispatch_site(known: Vec<ResolvedCallCandidate>, has_unknown: bool) -> ResolvedCallSite {
    ResolvedCallSite {
        file: std::sync::Arc::from(Path::new("entry.mts")),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "selected".into(),
        target: ResolvedCallTarget::Alternatives(std::sync::Arc::new(
            ResolvedCallAlternatives::new(known, has_unknown),
        )),
        extras: None,
        target_node: None,
    }
}

#[test]
fn proof_dispatch_counts_nodeless_and_unknown_alternatives() {
    let node = NodeId::callable("leaf.mts", "leaf", CallableId(1));
    let repository = ResolvedCallCandidate {
        target: KnownCallTarget::RepositoryFunction {
            file: std::sync::Arc::from(Path::new("leaf.mts")),
            scope: "leaf".into(),
        },
        node: Some(node.clone()),
    };
    let aliased_repository = ResolvedCallCandidate {
        target: KnownCallTarget::ModuleExport {
            specifier: "./leaf.mjs".into(),
            export_path: "leaf".into(),
            repository_target: Some(Box::new((
                std::sync::Arc::from(Path::new("leaf.mts")),
                "leaf".into(),
            ))),
            callable_id: Some(CallableId(1)),
        },
        node: Some(node),
    };
    let nodeless = ResolvedCallCandidate {
        target: KnownCallTarget::ModuleExport {
            specifier: "@fixture/dispatcher".into(),
            export_path: "dispatcher.callback".into(),
            repository_target: None,
            callable_id: None,
        },
        node: None,
    };

    assert!(complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone()],
        false,
    )));
    assert!(complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone(), aliased_repository],
        false,
    )));
    assert!(!complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone(), nodeless],
        false,
    )));
    assert!(!complete_single_dispatch_target(&dispatch_site(
        vec![repository],
        true,
    )));
}
