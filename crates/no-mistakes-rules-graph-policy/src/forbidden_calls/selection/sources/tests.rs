use super::CallerSources;
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::{
    NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use no_mistakes_core::fx::FxHashSet;
use std::path::PathBuf;

fn site(file: &str, caller: Option<&str>, caller_id: Option<CallableId>) -> ResolvedCallSite {
    ResolvedCallSite {
        file: PathBuf::from(file),
        caller: caller.map(Into::into),
        caller_id,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "fetch".into(),
        target: ResolvedCallTarget::Global {
            name: "fetch".into(),
        },
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    }
}

#[test]
fn a_remembered_answer_never_covers_another_caller() {
    let file = PathBuf::from("src/app.ts");
    let sources: FxHashSet<NodeId> = [NodeId::callable(&file, "run", CallableId(1))]
        .into_iter()
        .collect();
    let reached = site("src/app.ts", Some("run"), Some(CallableId(1)));
    let others = [
        site("src/app.ts", Some("run"), Some(CallableId(2))),
        site("src/app.ts", Some("run"), None),
        site("src/app.ts", None, None),
        site("src/other.ts", Some("run"), Some(CallableId(1))),
    ];
    let mut callers = CallerSources::new(&sources);
    for other in &others {
        assert!(callers.source(&reached, |_| true).is_some());
        assert!(callers.source(&reached, |_| true).is_some());
        assert!(callers.source(other, |_| true).is_none());
        assert!(callers.source(other, |_| true).is_none());
    }
}

#[test]
fn an_unselected_file_is_not_a_source() {
    let file = PathBuf::from("src/app.ts");
    let sources: FxHashSet<NodeId> = [NodeId::file(&file)].into_iter().collect();
    let call = site("src/app.ts", None, None);
    let mut callers = CallerSources::new(&sources);
    assert!(callers.source(&call, |_| false).is_none());
    assert!(callers.source(&call, |_| true).is_none(), "remembered");
}
