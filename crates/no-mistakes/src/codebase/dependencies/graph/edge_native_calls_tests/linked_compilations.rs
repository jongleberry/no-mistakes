use super::{build_native_graph, has_call_edge, rel, sites_in_caller, GraphBuildPlan};
use std::path::Path;

fn check(caller: &str, targets: &[(&str, &str)]) {
    let root = rel(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/linked-compilations",
    )
    .canonicalize()
    .unwrap();
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let file = rel(&root, "Caller.cs");
    let sites = sites_in_caller(&graph, &file, caller);
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].target_nodes().len(), targets.len(), "{sites:?}");
    // Native resolution does not bind extension syntax. A's possible extension
    // must not become a definite instance call just because B binds it.
    assert_eq!(sites[0].has_unknown_target(), caller == "Caller.Invoke");
    for (path, symbol) in targets {
        assert!(
            has_call_edge(&graph, &file, caller, &rel(&root, path), symbol),
            "{path} {symbol}: {:?}",
            sites_in_caller(&graph, &file, caller)
        );
    }
}

#[test]
fn linked_compilation_method() {
    check(
        "Caller.Method",
        &[("A/Target.cs", "Foo.Go"), ("B/Target.cs", "Foo.Go")],
    );
}

#[test]
fn linked_compilation_implicit_constructor() {
    check(
        "Caller.Construct",
        &[("A/Target.cs", "Widget"), ("B/Target.cs", "Widget")],
    );
}

#[test]
fn linked_compilation_global_alias() {
    check(
        "Caller.Alias",
        &[
            ("A/Target.cs", "SideA.Service.Run"),
            ("B/Target.cs", "SideB.Service.Run"),
        ],
    );
}

#[test]
fn linked_compilation_global_static() {
    check(
        "Caller.Imported",
        &[
            ("A/Target.cs", "SideA.Service.Run"),
            ("B/Target.cs", "SideB.Service.Run"),
        ],
    );
}

#[test]
fn linked_compilation_instance() {
    check("Caller.Invoke", &[("B/Receiver.cs", "Receiver.Read")]);
}
