use super::*;
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};

#[test]
fn terminal_selectors_use_unresolved_member_source_spelling() {
    let root = coverage_root();
    let app = application(
        "terminal",
        "roots: [{ file: src/selectors.mts }]\nunknownCalls: ignore\ntargets: [{ terminal: waitForTimeout }]",
    );
    let opts =
        options("roots: [{ file: src/selectors.mts }]\nunknownCalls: ignore\ntargets: [{ terminal: waitForTimeout }]");
    let site = ResolvedCallSite {
        extras: None,
        target_node: None,
        file: std::sync::Arc::from(root.join("src/selectors.mts")),
        caller: Some("timeoutCall".into()),
        caller_id: None,
        line: 24,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "page.waitForTimeout".into(),
        target: ResolvedCallTarget::Unknown,
    };

    assert_eq!(
        finding_for_site(&root, &app, "terminal, application #1", &opts, &site)
            .expect("typed parameter member call matches terminal selector")
            .target
            .as_deref(),
        Some("terminal `waitForTimeout`")
    );

    let bare = ResolvedCallSite {
        extras: None,
        target_node: None,
        source_callee: "waitForTimeout".into(),
        ..site
    };
    assert!(
        finding_for_site(&root, &app, "terminal, application #1", &opts, &bare).is_none(),
        "bare unknown identifiers must not match a terminal selector"
    );
}
