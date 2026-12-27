use super::*;

#[test]
fn rust_flow_reverse_query_selects_only_imported_items() {
    let root = fixture_root("rust-lichen-symbols");
    for (name, count) in [("trim", 1), ("sleep", 0)] {
        let args = TraverseArgs {
            root: Some(root.clone()),
            files: vec![format!("src/reed.rs#{name}").into()],
            depth: Some(1),
            ..Default::default()
        };
        let mut shared = SharedTraversalContext::prepare(
            root.clone(),
            None,
            None,
            graph::GraphBuildPlan::all().with_symbols(true),
        )
        .unwrap();
        let result =
            collect_and_filter_entries_shared(&args, Direction::Dependents, &root, &mut shared)
                .unwrap();
        assert_eq!(shared.graph_build_count(), 1, "{name}");
        assert_eq!(result.file_paths().count(), count, "{name}");
    }
}

#[test]
fn rust_private_item_reverse_query_builds_one_graph() {
    let root = fixture_root("rust-private-item-symbols");
    for (target, expected) in [
        (
            "src/lib.rs#helper",
            vec!["src/child.rs", "src/child_glob.rs"],
        ),
        ("src/lib.rs#quiet", vec![]),
        ("src/cove.rs#secret", vec![]),
    ] {
        let args = TraverseArgs {
            root: Some(root.clone()),
            files: vec![target.into()],
            depth: Some(1),
            ..Default::default()
        };
        let mut shared = SharedTraversalContext::prepare(
            root.clone(),
            None,
            None,
            graph::GraphBuildPlan::all().with_symbols(true),
        )
        .unwrap();
        let result =
            collect_and_filter_entries_shared(&args, Direction::Dependents, &root, &mut shared)
                .unwrap();
        assert_eq!(shared.graph_build_count(), 1, "{target}");
        let actual: Vec<String> = result
            .file_paths()
            .map(|p| {
                p.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(actual, expected, "{target}");
    }
}

fn saved_graph() -> (PathBuf, DepGraph, graph::SymbolIndex) {
    let root = fixture_root("simple");
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = build_graph(&root, &tsconfig);
    let symbols = graph::SymbolIndex::build_from_root(&root, &tsconfig).unwrap();
    (root, graph, symbols)
}

#[test]
fn plain_symbol_projection_roots_respect_excluded_intermediate_files() {
    let (root, graph, symbols) = saved_graph();
    let file = root.join("c.mts");
    let roots = [Entrypoint {
        file: file.clone(),
        node: NodeId::file(file),
        symbol: None,
    }];
    let names = |entries: Vec<graph::NodeEntry>| {
        entries
            .into_iter()
            .map(|entry| entry.node.display_name(&root))
            .collect::<Vec<_>>()
    };
    let complete = resolve_symbol_dependents(&root, &roots, None, None, &graph, &symbols, None);
    assert_eq!(names(complete), ["b.mts", "a.mts"]);
    let excluded = std::collections::HashSet::from([root.join("b.mts")]);
    let pruned =
        resolve_symbol_dependents(&root, &roots, None, None, &graph, &symbols, Some(&excluded));
    assert!(pruned.is_empty(), "{pruned:?}");
    let shallow = resolve_symbol_dependents(
        &root,
        &roots,
        Some(1),
        None,
        &graph,
        &symbols,
        Some(&std::collections::HashSet::new()),
    );
    assert_eq!(names(shallow), ["b.mts"]);
}

#[test]
fn dependency_json_and_yaml_serializers_preserve_the_same_graph_records() {
    let (root, graph, symbols) = saved_graph();
    let file = root.join("c.mts");
    let roots = [Entrypoint {
        file: file.clone(),
        node: NodeId::file(file),
        symbol: None,
    }];
    let entries = resolve_symbol_dependents(&root, &roots, None, None, &graph, &symbols, None);
    let labels = vec!["c.mts".to_owned()];
    let mut json = Vec::new();
    write_entries(Format::Json, &labels, &entries, &root, &mut json).unwrap();
    let mut yaml = Vec::new();
    write_entries(Format::Yml, &labels, &entries, &root, &mut yaml).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let yaml: serde_yaml::Value = serde_yaml::from_slice(&yaml).unwrap();
    assert_eq!(json, serde_json::to_value(yaml).unwrap());
    assert_eq!(json["roots"], serde_json::json!(["c.mts"]));
    let files = json["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["path"], "b.mts");
    assert_eq!(files[0]["depth"], 1);
    assert_eq!(files[1]["path"], "a.mts");
    assert_eq!(files[1]["depth"], 2);
}

#[test]
fn rust_symbol_dependents_follow_reexports_without_barrel_fanout() {
    let root = fixture_root("rust-symbol-dependents-reexports");
    let run_query = |target: &str| {
        let args = TraverseArgs {
            root: Some(root.clone()),
            files: vec![target.into()],
            ..Default::default()
        };
        let mut shared = SharedTraversalContext::prepare(
            root.clone(),
            None,
            None,
            graph::GraphBuildPlan::all().with_symbols(true),
        )
        .unwrap();
        let result =
            collect_and_filter_entries_shared(&args, Direction::Dependents, &root, &mut shared)
                .unwrap();
        if target == "src/record.rs#inspect" {
            let gap = result
                .diagnostics
                .iter()
                .find(|gap| gap.detail.contains(".inspect()"))
                .expect("unresolved receiver call");
            assert_eq!(
                gap.file.as_deref(),
                Some(std::path::Path::new("src/receiver.rs"))
            );
            assert_eq!(
                gap.candidates,
                vec![std::path::PathBuf::from("src/record.rs")]
            );
        }
        let mut paths: Vec<String> = result
            .file_paths()
            .map(|p| {
                p.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        paths.sort();
        paths
    };

    assert_eq!(
        run_query("src/lib.rs#spark"),
        vec!["src/downstream.rs", "src/use_alpha.rs"]
    );
    assert_eq!(run_query("src/lib.rs#gleam"), vec!["src/use_gleam.rs"]);
    assert_eq!(
        run_query("src/alpha.rs#spark"),
        vec![
            "src/calls_dual.rs",
            "src/calls_mixed.rs",
            "src/downstream.rs",
            "src/dual_alias.rs",
            "src/lib.rs",
            "src/mixed.rs",
            "src/use_alpha.rs",
            "src/use_gleam.rs",
        ]
    );
    assert_eq!(
        run_query("src/limits.rs#STEP"),
        vec![
            "src/calls_dual_fmt.rs",
            "src/calls_fmt.rs",
            "src/dual_fmt_alias.rs",
            "src/fmt_reexport.rs",
            "src/nested.rs",
            "src/patterns.rs",
            "src/uses_nested.rs",
            "src/uses_pattern.rs",
        ]
    );
    assert_eq!(run_query("src/record.rs#open"), vec!["src/use_record.rs"]);
    assert!(run_query("src/record.rs#inspect").is_empty());
    assert_eq!(
        run_query("src/other_record.rs#open"),
        vec!["src/use_other_record.rs"]
    );
    let desc = run_query("src/traits.rs#Describe");
    assert!(
        desc.contains(&"src/trait_reexport.rs".to_string()),
        "{desc:?}"
    );
    assert!(desc.contains(&"src/calls_trait.rs".to_string()), "{desc:?}");
    assert!(
        run_query("src/qualified_impl.rs#open_both").is_empty(),
        "qualified impl of crate::record::Record must not link callers of other_record::Record"
    );
}
