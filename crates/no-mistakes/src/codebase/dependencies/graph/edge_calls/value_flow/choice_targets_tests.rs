use no_mistakes_ts_facts::extract::{CallableId, InvocationKind};
use crate::codebase::dependencies::NodeId;
use super::*;
use crate::codebase::analysis_session::PathInterner;

fn site(target: ResolvedCallTarget, node: Option<NodeId>) -> ResolvedCallSite {
    ResolvedCallSite {
        file: std::sync::Arc::from(std::path::Path::new("entry.mts")),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "query".into(),
        target,
        extras: None,
        target_node: node.map(Box::new),
    }
}
#[test]
fn choices_keep_unknown_and_deduplicate_identical_nodes() {
    let known = site(
        ResolvedCallTarget::Global {
            name: "read".into(),
        },
        None,
    );
    let interner = PathInterner::new();
    let result = target(
        &interner,
        &[
            known.clone(),
            known,
            site(ResolvedCallTarget::Unknown, None),
        ],
    );
    let ResolvedCallTarget::Alternatives(value) = result else {
        panic!("known alternatives")
    };
    assert_eq!(value.known().len(), 1);
    assert!(value.has_unknown);
    assert_eq!(target(&interner, &[]), ResolvedCallTarget::Unknown);
    assert_eq!(
        target(&interner, &[site(ResolvedCallTarget::Unknown, None)]),
        ResolvedCallTarget::Unknown
    );
}
#[test]
fn choices_preserve_each_module_selector_and_repository_node() {
    let interner = PathInterner::new();
    let node = NodeId::file("database.mts");
    let imported = site(
        ResolvedCallTarget::ModuleExport {
            specifier: "@vendor/db".into(),
            export_path: "query".into(),
            repository_target: Some(Box::new((
                std::sync::Arc::from(std::path::Path::new("database.mts")),
                "query".into(),
            ))),
            callable_id: Some(CallableId(7)),
        },
        Some(node.clone()),
    );
    let local = site(
        ResolvedCallTarget::RepositoryFunction {
            file: std::sync::Arc::from(std::path::Path::new("database.mts")),
            scope: "query".into(),
        },
        Some(node.clone()),
    );
    let value = target(&interner, &[imported, local]);
    let combined = site(value, None);
    assert_eq!(combined.targets().len(), 2);
    assert_eq!(combined.target_nodes().collect::<Vec<_>>(), vec![&node]);
    assert!(!combined.has_unknown_target());
    assert_eq!(
        target(&interner, std::slice::from_ref(&combined)),
        combined.target
    );
}
