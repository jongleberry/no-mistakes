use super::*;

#[test]
fn rust_flow_keeps_each_imported_symbol_separate() {
    for (target, consumers) in [
        ("src/reed.rs#grow", vec!["src/lib.rs"]),
        ("src/reed.rs#trim", vec!["src/lib.rs"]),
        ("src/reed.rs#sleep", vec![]),
        ("src/lib.rs#sprout", vec!["src/actual.rs"]),
        ("src/actual.rs#branch", vec!["src/lib.rs"]),
        ("src/grove.rs#branch", vec![]),
        ("src/meadow.rs#pluck", vec!["src/lib.rs", "src/picker.rs"]),
        ("src/meadow.rs#rest", vec![]),
    ] {
        let report = run(&FlowOptions {
            target: target.to_owned(),
            root: fixture_root("rust-lichen-symbols"),
            tsconfig: None,
            config: None,
            direction: FlowDirection::Dependents,
            depth: 1,
            relationships: vec![RelationshipArg::Rust],
        })
        .unwrap();
        let actual: Vec<_> = report
            .edges
            .iter()
            .filter(|edge| edge.to == target && edge.kind == "rust-use")
            .map(|edge| edge.from.as_str())
            .collect();
        assert_eq!(actual, consumers, "{target}");
    }
}

#[test]
fn rust_flow_indexes_private_items_visible_to_child_modules() {
    for (target, consumers) in [
        (
            "src/lib.rs#helper",
            vec!["src/child.rs", "src/child_glob.rs"],
        ),
        ("src/lib.rs#quiet", vec![]),
        ("src/lib.rs#open", vec!["src/child.rs"]),
        ("src/cove.rs#tide", vec!["src/ridge.rs"]),
        ("src/cove.rs#secret", vec![]),
    ] {
        let report = run(&FlowOptions {
            target: target.to_owned(),
            root: fixture_root("rust-private-item-symbols"),
            tsconfig: None,
            config: None,
            direction: FlowDirection::Dependents,
            depth: 1,
            relationships: vec![RelationshipArg::Rust],
        })
        .unwrap();
        let actual: Vec<_> = report
            .edges
            .iter()
            .filter(|edge| edge.to == target && edge.kind == "rust-use")
            .map(|edge| edge.from.as_str())
            .collect();
        assert_eq!(actual, consumers, "{target}");
    }
}

#[test]
fn flow_query_covers_deps_and_dependents_directions() {
    let root = fixture_root("tests-impact-symbol");
    for direction in [FlowDirection::Deps, FlowDirection::Dependents] {
        let report = run(&FlowOptions {
            target: "utils.mts#parseDate".to_string(),
            root: root.clone(),
            tsconfig: None,
            config: None,
            direction,
            depth: 1,
            relationships: vec![RelationshipArg::Import],
        })
        .unwrap();

        assert_eq!(report.target, "utils.mts#parseDate");
        assert!(report
            .nodes
            .iter()
            .any(|node| node.id == "utils.mts#parseDate"));
    }
}

#[test]
fn flow_query_symbol_dependents_skip_owner_file_bridge() {
    let root = fixture_root("tests-impact-symbol");
    let report = run(&FlowOptions {
        target: "utils.mts#parseDate".to_string(),
        root,
        tsconfig: None,
        config: None,
        direction: FlowDirection::Dependents,
        depth: 1,
        relationships: vec![RelationshipArg::Import],
    })
    .unwrap();

    assert!(report
        .nodes
        .iter()
        .any(|node| node.id == "utils.mts#parseDate"));
    assert!(!report.nodes.iter().any(|node| node.id == "utils.mts"));
}

#[test]
fn flow_ignores_automatic_ignored_tsconfig_but_honors_explicit_path() {
    let fixture = gitignore_fixture();
    let options = |tsconfig| FlowOptions {
        target: "entry.ts".to_string(),
        root: fixture.path().to_path_buf(),
        tsconfig,
        config: None,
        direction: FlowDirection::Deps,
        depth: 1,
        relationships: vec![RelationshipArg::Import],
    };

    let automatic = run(&options(None)).unwrap();
    assert!(automatic
        .nodes
        .iter()
        .any(|node| { node.kind == "module" && node.module.as_deref() == Some("@lib/forbidden") }));
    assert!(!automatic
        .nodes
        .iter()
        .any(|node| node.file.as_deref() == Some("src/forbidden.ts")));

    let explicit = run(&options(Some(PathBuf::from("tsconfig.json")))).unwrap();
    assert!(explicit
        .nodes
        .iter()
        .any(|node| node.file.as_deref() == Some("src/forbidden.ts")));
}
