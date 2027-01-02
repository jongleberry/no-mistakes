// no-mistakes-disable-file test-correspondence: exercises HTTP method and path-affix route matching end-to-end across server_routes and DepGraph
use super::*;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::ts_resolver::load_tsconfig;

const FIXTURES: &[&str] = &[
    "method-and-affix-matching",
    "method-and-affix-matching-reversed",
];

fn has_edge(report: &ProjectReport, from: &str, to: &str) -> bool {
    report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::ClientCall && edge.from == from && edge.to == to)
}

fn dependents_of(graph: &DepGraph, root: &Path, target: &str) -> Vec<String> {
    let mut out: Vec<String> = graph
        .dependents_of_node(&NodeId::file(root.join(target)))
        .into_iter()
        .flatten()
        .filter_map(|(node, _)| {
            node.as_file()
                .and_then(|p| p.strip_prefix(root).ok())
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn server_edges_filter_impossible_methods_and_affixes_in_both_orders() {
    for name in FIXTURES {
        let root = root_fixture(name);
        let report = analyze_project(&root, None, &[]).unwrap();

        // `route` and `rawPath` remain unchanged.
        assert!(
            report.routes.iter().any(|r| {
                r.file == "backend/api/docs-md.ts"
                    && r.route == "/api/docs/*"
                    && r.raw_path == "/api/docs/:name.md"
            }),
            "{name}: {:?}",
            report.routes
        );
        assert!(
            report.routes.iter().any(|r| {
                r.file == "backend/api/docs-md.ts"
                    && r.route == "/api/docs/prefixed/v-:name.md"
                    && r.raw_path == "/api/docs/prefixed/v-:name.md"
            }),
            "{name}: {:?}",
            report.routes
        );

        // Impossible links removed.
        for (from, to) in [
            ("src/items-get-client.ts", "/api/items"),
            ("e2e/items-get.spec.ts", "/api/items"),
            ("src/multi-delete-client.ts", "/api/multi"),
            ("src/notes-txt-client.ts", "/api/notes/*"),
            (
                "src/prefixed-bad-prefix-client.ts",
                "/api/docs/prefixed/v-:name.md",
            ),
            (
                "src/prefixed-bad-suffix-client.ts",
                "/api/docs/prefixed/v-:name.md",
            ),
        ] {
            assert!(
                !has_edge(&report, from, to),
                "{name}: unexpected {from} -> {to}"
            );
        }

        // Valid and uncertain links kept.
        for (from, to) in [
            ("src/items-post-client.ts", "/api/items"),
            ("e2e/items-post.spec.ts", "/api/items"),
            ("src/items-unknown-method-client.ts", "/api/items"),
            ("src/head-on-get-client.ts", "/api/items-read"),
            ("src/head-explicit-client.ts", "/api/health"),
            ("src/all-post-client.ts", "/api/any"),
            ("src/all-post-client.ts", "/api/use-any"),
            ("src/multi-get-client.ts", "/api/multi"),
            ("src/multi-post-client.ts", "/api/multi"),
            ("src/notes-md-client.ts", "/api/notes/*"),
            ("src/docs-txt-client.ts", "/api/docs/*"),
            ("src/docs-md-client.ts", "/api/docs/*"),
            ("src/docs-dynamic-client.ts", "/api/docs/*"),
            ("src/docs-dynamic-txt-client.ts", "/api/docs/*"),
            ("src/docs-dynamic-md-client.ts", "/api/docs/*"),
            ("e2e/docs-dynamic.spec.ts", "/api/docs/*"),
            (
                "src/prefixed-good-client.ts",
                "/api/docs/prefixed/v-:name.md",
            ),
            (
                "src/prefixed-dynamic-client.ts",
                "/api/docs/prefixed/v-:name.md",
            ),
        ] {
            assert!(
                has_edge(&report, from, to),
                "{name}: missing {from} -> {to}"
            );
        }
    }
}

#[test]
fn dependents_filter_impossible_links_while_test_impact_keeps_recall() {
    for name in FIXTURES {
        let root = crate::codebase::ts_resolver::normalize_path(&root_fixture(name));
        let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();

        let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();

        let items_post = dependents_of(&graph, &root, "backend/api/items-post.ts");
        assert!(
            !items_post.contains(&"src/items-get-client.ts".to_string()),
            "{name}: {items_post:?}"
        );
        assert!(
            !items_post.contains(&"e2e/items-get.spec.ts".to_string()),
            "{name}: {items_post:?}"
        );
        assert!(
            items_post.contains(&"src/items-post-client.ts".to_string()),
            "{name}: {items_post:?}"
        );
        assert!(
            items_post.contains(&"src/items-unknown-method-client.ts".to_string()),
            "{name}: {items_post:?}"
        );

        let health_get = dependents_of(&graph, &root, "backend/api/health-get.ts");
        let health_head = dependents_of(&graph, &root, "backend/api/health-head.ts");
        assert!(
            !health_get.contains(&"src/head-explicit-client.ts".to_string()),
            "{name}: {health_get:?}"
        );
        assert!(
            health_head.contains(&"src/head-explicit-client.ts".to_string()),
            "{name}: {health_head:?}"
        );

        let docs_md = dependents_of(&graph, &root, "backend/api/docs-md.ts");
        assert!(
            !docs_md.contains(&"src/docs-txt-client.ts".to_string()),
            "{name}: {docs_md:?}"
        );
        assert!(
            !docs_md.contains(&"src/docs-dynamic-txt-client.ts".to_string()),
            "{name}: {docs_md:?}"
        );
        assert!(
            !docs_md.contains(&"e2e/docs-txt.spec.ts".to_string()),
            "{name}: {docs_md:?}"
        );
        assert!(
            !docs_md.contains(&"src/prefixed-bad-prefix-client.ts".to_string()),
            "{name}: {docs_md:?}"
        );
        assert!(
            !docs_md.contains(&"src/prefixed-bad-suffix-client.ts".to_string()),
            "{name}: {docs_md:?}"
        );
        for expected in [
            "src/docs-md-client.ts",
            "src/docs-dynamic-md-client.ts",
            "e2e/docs-md.spec.ts",
            "src/prefixed-good-client.ts",
            "src/prefixed-dynamic-client.ts",
        ] {
            assert!(
                docs_md.contains(&expected.to_string()),
                "{name}: missing {expected} in {docs_md:?}"
            );
        }

        for computed in ["src/docs-dynamic-client.ts", "e2e/docs-dynamic.spec.ts"] {
            assert!(
                docs_md.iter().any(|file| file == computed),
                "{name}: expected uncertain match {computed} in {docs_md:?}"
            );
        }
        let dep_uncertain = |target: &str, caller: &str| {
            graph
                .dependents_of(&[NodeId::file(root.join(target))], None, None)
                .into_iter()
                .find(|entry| entry.node.as_file() == Some(root.join(caller).as_path()))
                .map(|entry| entry.uncertain)
        };
        assert_eq!(
            dep_uncertain("backend/api/docs-md.ts", "src/docs-dynamic-client.ts"),
            Some(true),
            "{name}"
        );
        assert_eq!(
            dep_uncertain("backend/api/docs-md.ts", "src/docs-md-client.ts"),
            Some(false),
            "{name}"
        );
        assert_eq!(
            dep_uncertain("backend/api/docs-any.ts", "src/docs-dynamic-client.ts"),
            Some(false),
            "{name}"
        );
        assert_eq!(
            dep_uncertain(
                "backend/api/items-post.ts",
                "src/items-unknown-method-client.ts"
            ),
            Some(true),
            "{name}"
        );
        assert_eq!(
            dep_uncertain("backend/api/items-post.ts", "src/items-post-client.ts"),
            Some(false),
            "{name}"
        );
        let notes = dependents_of(&graph, &root, "backend/api/notes-md.ts");
        assert!(
            notes
                .iter()
                .any(|file| file == "src/notes-dynamic-client.ts"),
            "{name}: {notes:?}"
        );

        let docs_any = dependents_of(&graph, &root, "backend/api/docs-any.ts");
        for expected in [
            "src/docs-txt-client.ts",
            "src/docs-md-client.ts",
            "src/docs-dynamic-client.ts",
            "src/docs-dynamic-txt-client.ts",
            "src/docs-dynamic-md-client.ts",
            "e2e/docs-txt.spec.ts",
            "e2e/docs-md.spec.ts",
            "e2e/docs-dynamic.spec.ts",
        ] {
            assert!(
                docs_any.contains(&expected.to_string()),
                "{name}: missing {expected} in {docs_any:?}"
            );
        }

        let next_post = dependents_of(&graph, &root, "web/app/api/next-post/route.ts");
        assert_eq!(
            next_post,
            vec!["src/next-post-post-client.ts".to_string()],
            "{name}"
        );

        let next_multi = dependents_of(&graph, &root, "web/app/api/next-multi/route.ts");
        assert!(
            !next_multi.contains(&"src/next-multi-delete-client.ts".to_string()),
            "{name}: {next_multi:?}"
        );
        assert!(
            next_multi.contains(&"src/next-multi-get-client.ts".to_string()),
            "{name}: {next_multi:?}"
        );

        // Plans retain method alternatives and reject disjoint path suffixes.
        let recall =
            DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::test_impact()).unwrap();
        let recall_items = dependents_of(&recall, &root, "backend/api/items-post.ts");
        assert!(
            recall_items.contains(&"e2e/items-get.spec.ts".to_string()),
            "{name}: {recall_items:?}"
        );
        assert!(
            recall_items.contains(&"e2e/items-post.spec.ts".to_string()),
            "{name}: {recall_items:?}"
        );

        let recall_docs = dependents_of(&recall, &root, "backend/api/docs-md.ts");
        assert!(
            !recall_docs.contains(&"e2e/docs-txt.spec.ts".to_string()),
            "{name}: {recall_docs:?}"
        );
        assert!(
            recall_docs.contains(&"e2e/docs-md.spec.ts".to_string()),
            "{name}: {recall_docs:?}"
        );
        assert!(
            recall_docs.contains(&"e2e/docs-dynamic.spec.ts".to_string()),
            "{name}: {recall_docs:?}"
        );
    }
}
