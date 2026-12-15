use super::*;
use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::fixtures::DepGraph;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::PathBuf;
use std::sync::Arc;

fn prepared() -> (CheckFactMap, DepGraph, PathBuf) {
    let root = normalize_path(
        &crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("3304-registry-routes"),
    );
    let files: Vec<_> = [
        "catalog.ts",
        "barrel.ts",
        "alias.ts",
        "consumer.ts",
        "common.cjs",
        "esm-direct.ts",
        "esm-nested.ts",
        "esm-named.ts",
        "esm-alias.ts",
        "esm-absent.ts",
        "esm-not-namespace.ts",
        "cjs-direct.cjs",
        "cjs-nested.cjs",
    ]
    .into_iter()
    .map(|name| root.join("src").join(name))
    .collect();
    let facts = CheckFactMap {
        files: files.clone(),
        ts: collect_ts_facts(&files)
            .into_iter()
            .map(|(file, ts)| {
                assert!(ts.parse_error.is_none(), "{file:?}: {:?}", ts.parse_error);
                (
                    file,
                    CheckFileFacts {
                        ts: Arc::new(ts),
                        ..Default::default()
                    }
                    .into(),
                )
            })
            .collect(),
    };
    let graph = DepGraph::fixture(&facts);
    (facts, graph, root)
}

#[test]
fn registry_routes_follow_named_namespace_and_eager_require_edges_only() {
    let (facts, graph, root) = prepared();
    let routes = RegistryRoutes::new(&facts);
    let mut mismatches = Vec::new();
    for (file, local, members, expected) in [
        ("esm-direct.ts", "direct", vec!["TABLES"], true),
        ("consumer.ts", "direct", vec!["TABLES"], false),
        ("common.cjs", "direct", vec!["TABLES"], false),
        ("esm-nested.ts", "nested", vec!["group", "TABLES"], true),
        ("esm-named.ts", "group", vec!["TABLES"], true),
        ("esm-alias.ts", "aliases", vec!["renamed"], true),
        ("esm-direct.ts", "direct", vec!["missing"], false),
        (
            "esm-not-namespace.ts",
            "notNamespace",
            vec!["accounts"],
            false,
        ),
        ("esm-absent.ts", "absent", vec!["TABLES"], false),
        ("cjs-direct.cjs", "direct", vec!["TABLES"], true),
        ("cjs-nested.cjs", "nested", vec!["TABLES"], true),
        ("cjs-direct.cjs", "picked", vec![], true),
        ("cjs-direct.cjs", "alias", vec![], false),
        ("common.cjs", "dynamic", vec!["TABLES"], false),
        ("cjs-direct.cjs", "returned", vec!["TABLES"], false),
    ] {
        let path = root.join("src").join(file);
        let members: Vec<_> = members.into_iter().map(str::to_owned).collect();
        let route = super::routes::registry_route(&graph, &routes, &path, local, &members);
        if route.is_some() != expected {
            mismatches.push(format!(
                "{file}: {local}.{members:?}: expected route={expected}, got {}",
                route.is_some()
            ));
        }
        if let Some(route) = route {
            if route.producer != root.join("src/catalog.ts") || route.exported != "TABLES" {
                mismatches.push(format!(
                    "{file}: {local}.{members:?}: wrong producer/export"
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
