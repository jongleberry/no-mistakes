use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

#[test]
fn swift_review() {
    let root = fixture_dir("swift-dispatch");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let file = rel(&root, "Sources/Inbox/Review.swift");
    let actual: Vec<_> = [
        "Worker.schedule",
        "Worker.start",
        "review",
        "Dispatcher.test",
        "nestedChoice",
    ]
    .into_iter()
    .flat_map(|caller| sites_in_caller(&graph, &file, caller))
    .map(|site| match &site.target {
        ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
        ResolvedCallTarget::ModuleExport {
            repository_target: Some(repo_target),
            ..
        } => repo_target.1.as_ref(),
        _ => "Unknown",
    })
    .collect();
    println!("Review targets = {actual:?}");
    assert_eq!(
        actual,
        [
            "Worker.send()#static",
            "Worker.send()",
            "String.projectHelper",
            "receive",
            "export",
            "Dispatcher.execute(block:)",
            "choose(done:)"
        ]
    );
}

#[test]
fn swift_shared_file() {
    use crate::codebase::{analysis_session::PathInterner, swift, ts_source};
    let root = fixture_dir("swift-dispatch");
    let file = rel(&root, "Sources/Inbox/Review.swift");
    let mut facts = swift::collect_swift_facts_with_options(
        &root,
        &ts_source::discover_visible_paths(&root),
        &[".".into()],
        None,
        &Default::default(),
        None,
        true,
    );
    // Model a shared Xcode source in a second target without the Post dependency.
    facts.packages[0]
        .targets
        .get_mut("Mirror")
        .unwrap()
        .members
        .extend([file.clone(), rel(&root, "Sources/Inbox/Shared.swift")]);
    let output = swift::resolve_swift_invocations(
        &facts,
        super::super::CallTraversal::Transitive,
        &PathInterner::new(),
    );
    let calls: Vec<_> = output
        .call_sites
        .iter()
        .filter(|s| s.file.as_ref() == file.as_path() && s.caller.as_deref() == Some("sharedSource"))
        .map(|s| s.target_node.is_some())
        .collect();
    println!("Shared source edges = {calls:?}");
    assert_eq!(calls, [false, true, true]);
}

#[test]
fn swift_binary_imports() {
    let root = fixture_dir("swift-dispatch");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let file = rel(&root, "VendorCase/Sources/Consumer/Another.swift");
    let calls = sites_in_caller(&graph, &file, "another");
    let scoped = rel(&root, "VendorCase/Sources/Consumer/Scoped.swift");
    let imported = sites_in_caller(&graph, &scoped, "scoped");
    let separate = sites_in_caller(&graph, &file, "separate");
    println!(
        "Other binary = {:?}, fileprivate = {:?}, scoped = {:?}",
        separate[0].target, calls[0].target, imported[0].target
    );
    assert_eq!(separate[0].target, ResolvedCallTarget::Unknown);
    assert_eq!(imported[0].target, ResolvedCallTarget::Unknown);
    assert_eq!(calls[0].target, ResolvedCallTarget::Unknown);
}
