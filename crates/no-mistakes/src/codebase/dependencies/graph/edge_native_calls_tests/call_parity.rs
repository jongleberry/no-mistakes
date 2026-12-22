use super::*;
use std::collections::BTreeSet;
use tree_sitter::{Language, Node, Parser};

fn collect_node_offsets(
    source: &str,
    lang: Language,
    should_count: impl Fn(Node<'_>) -> bool,
) -> BTreeSet<u32> {
    let mut parser = Parser::new();
    parser.set_language(&lang).expect("grammar");
    let tree = parser.parse(source, None).expect("parse");
    let mut offsets = BTreeSet::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if should_count(node) {
            offsets.insert(node.start_byte() as u32);
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    offsets
}

#[test]
fn every_rust_call_node_in_saved_fixtures_produces_a_site() {
    let root = fixture_dir("rust");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let app_dir = rel(&root, "crates/app");
    let rs_files: Vec<_> = files
        .into_iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("rs") && p.starts_with(&app_dir))
        .collect();
    assert!(!rs_files.is_empty());
    for file in rs_files {
        let src = std::fs::read_to_string(&file).expect("read rs fixture");
        // Every `call_expression` in the syntax tree must produce a site; zero skips.
        let expected = collect_node_offsets(&src, tree_sitter_rust::LANGUAGE.into(), |n| {
            n.kind() == "call_expression"
        });
        let actual: BTreeSet<u32> = graph
            .call_sites_in_file(&file)
            .iter()
            .map(|s| s.offset)
            .collect();
        let missing: Vec<u32> = expected.difference(&actual).copied().collect();
        assert!(
            missing.is_empty(),
            "Rust fixture {} dropped call_expression offsets: {missing:?}",
            file.display()
        );
    }
}

#[test]
fn every_swift_call_node_in_saved_fixtures_produces_a_site() {
    let root = fixture_dir("swift");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let swift_sources = rel(&root, "Packages/DemoPkg/Sources");
    let swift_files: Vec<_> = files
        .into_iter()
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("swift")
                && p.starts_with(&swift_sources)
        })
        .collect();
    assert!(!swift_files.is_empty());
    for file in swift_files {
        let src = std::fs::read_to_string(&file).expect("read swift fixture");
        // Every `call_expression` in the syntax tree must produce a site; zero skips.
        let expected = collect_node_offsets(&src, tree_sitter_swift::LANGUAGE.into(), |n| {
            n.kind() == "call_expression"
        });
        let actual: BTreeSet<u32> = graph
            .call_sites_in_file(&file)
            .iter()
            .map(|s| s.offset)
            .collect();
        let missing: Vec<u32> = expected.difference(&actual).copied().collect();
        assert!(
            missing.is_empty(),
            "Swift fixture {} dropped call_expression offsets: {missing:?}",
            file.display()
        );
    }
}

#[test]
fn every_csharp_call_node_in_saved_fixtures_produces_a_site() {
    let root = fixture_dir("dotnet");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let cs_src = rel(&root, "src");
    let cs_unconfigured = rel(&root, "src/Unconfigured");
    let cs_files: Vec<_> = files
        .into_iter()
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("cs")
                && p.starts_with(&cs_src)
                && !p.starts_with(&cs_unconfigured)
        })
        .collect();
    assert!(!cs_files.is_empty());
    for file in cs_files {
        let src = std::fs::read_to_string(&file).expect("read cs fixture");
        // Intentional skip: an `invocation_expression` directly owned by a
        // `conditional_access_expression` (e.g. `a?.M()`) is recorded once at the
        // `conditional_access_expression` offset rather than double-counted.
        let expected = collect_node_offsets(&src, tree_sitter_c_sharp::LANGUAGE.into(), |n| {
            match n.kind() {
                "object_creation_expression" => true,
                "invocation_expression" => {
                    !matches!(n.parent().map(|p| p.kind()), Some("conditional_access_expression"))
                }
                "conditional_access_expression" => {
                    let mut c = n.walk();
                    let found = n
                        .named_children(&mut c)
                        .any(|ch| ch.kind() == "invocation_expression");
                    found
                }
                _ => false,
            }
        });
        let actual: BTreeSet<u32> = graph
            .call_sites_in_file(&file)
            .iter()
            .map(|s| s.offset)
            .collect();
        let missing: Vec<u32> = expected.difference(&actual).copied().collect();
        assert!(
            missing.is_empty(),
            "C# fixture {} dropped call offsets: {missing:?}",
            file.display()
        );
    }
}
