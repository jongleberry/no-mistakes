use super::analyze_project;
use crate::server_routes::tests::fixture;

#[test]
fn inline_commonjs_router_checks_every_argument_after_the_prefix() {
    let root = fixture("inline-middleware");
    let all = analyze_project(&root, None, &[]).unwrap();
    let paths: Vec<_> = all.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/market/bolts", "/orders", "/market/drills"]);
    assert!(all.diagnostics.is_empty());
    for route in all.routes {
        let selected = analyze_project(&root, None, std::slice::from_ref(&route.file)).unwrap();
        assert_eq!(selected.routes, [route]);
        assert!(selected.diagnostics.is_empty());
    }
}

#[test]
fn inline_commonjs_router_preserves_identifier_ancestors() {
    let root = fixture("inline-identifier");
    let all = analyze_project(&root, None, &[]).unwrap();
    let selected = analyze_project(&root, None, &["goods.js".into()]).unwrap();
    assert!(all.routes.iter().any(|r| r.route == "/api/items/bolts"));
    assert_eq!(selected.routes, all.routes);
    assert_eq!(selected.diagnostics, all.diagnostics);
}

#[test]
fn inline_commonjs_router_keeps_the_selected_child_prefix_warning() {
    for (case, line) in [("inline-prefix", 4), ("inline-reassigned", 5)] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        let selected = analyze_project(&root, None, &["goods.js".into()]).unwrap();
        assert_eq!(all.diagnostics.len(), 1);
        let warning = &all.diagnostics[0];
        assert_eq!(warning.file, "shop.js");
        assert_eq!(warning.line, line);
        assert_eq!(warning.message, "Cannot resolve CommonJS mount prefix");
        assert_eq!(selected.diagnostics, all.diagnostics);
        assert_eq!(selected.routes, all.routes);
        assert_eq!(selected.routes[0].route, "/bolts");
    }
}

#[test]
fn inline_commonjs_router_skips_required_middleware_functions() {
    let root = fixture("inline-auth");
    let all = analyze_project(&root, None, &[]).unwrap();
    assert!(all.diagnostics.is_empty(), "{:?}", all.diagnostics);
    assert_eq!(all.routes.len(), 1);
    assert_eq!(all.routes[0].route, "/market/bolts");
    let parent = analyze_project(&root, None, &["shop.js".into()]).unwrap();
    assert!(parent.routes.is_empty());
    assert_eq!(parent.diagnostics, all.diagnostics);
}

#[test]
fn inline_commonjs_router_warns_for_a_function_wrapping_a_router() {
    let root = fixture("inline-wrapper");
    let all = analyze_project(&root, None, &[]).unwrap();
    assert_eq!(all.routes.len(), 1);
    assert_eq!(all.routes[0].route, "/bolts");
    assert_eq!(all.diagnostics.len(), 1);
    let warning = &all.diagnostics[0];
    assert_eq!(warning.file, "shop.js");
    assert_eq!(warning.line, 3);
    assert_eq!(warning.message, "Cannot resolve CommonJS router export");
    for file in ["shop.js", "goods.js"] {
        let selected = analyze_project(&root, None, &[file.into()]).unwrap();
        assert_eq!(selected.diagnostics, all.diagnostics, "{file}");
    }
}

#[test]
fn inline_commonjs_router_warns_for_a_dynamic_source_after_middleware() {
    let report = analyze_project(&fixture("inline-source"), None, &[]).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    let warning = &report.diagnostics[0];
    assert_eq!(warning.line, 5);
    assert_eq!(warning.message, "Cannot resolve CommonJS mount source");
}

#[test]
fn inline_commonjs_router_requires_a_proven_middleware_export_to_skip_the_warning() {
    for case in [
        "recursive-spread",
        "index-arguments",
        "index-rest",
        "field-chain",
        "indexed-alias",
        "error-apply",
        "context",
        "next-choice",
        "next-first",
        "error-spread",
        "closure-calls",
        "local-console",
        "unknown-expression",
        "await-input",
        "indexed-fields",
        "context-field",
        "opaque-auth",
        "factory-auth",
        "array-auth",
        "esm-auth",
        "cors-prefix",
    ] {
        for count in [2, 3] {
            let name = format!("inline-proof-{case}-{count}");
            let root = fixture(&name);
            for filtered in [false, true] {
                let filters = filtered
                    .then(|| "goods.js".into())
                    .into_iter()
                    .collect::<Vec<_>>();
                let report = analyze_project(&root, None, &filters).unwrap();
                let path = if count == 3 && case != "cors-prefix" {
                    "/market/bolts"
                } else {
                    "/bolts"
                };
                assert_eq!(report.routes.len(), 1, "{name} {filtered}");
                assert_eq!(report.routes[0].route, path, "{name} {filtered}");
                let expected = match case {
                    "field-chain" | "indexed-fields" | "context-field" | "opaque-auth" => None,
                    "factory-auth" | "array-auth" | "esm-auth" if filtered => None,
                    "cors-prefix" => Some("Cannot resolve CommonJS mount prefix"),
                    _ => Some("Cannot resolve CommonJS router export"),
                };
                let warnings: Vec<_> = report
                    .diagnostics
                    .iter()
                    .map(|warning| warning.message.as_str())
                    .collect();
                assert_eq!(warnings, expected.as_slice(), "{name} {filtered}");
            }
        }
    }
}

#[test]
fn inline_commonjs_router_tracks_indirect_targets_and_arguments() {
    for case in [
        "selected",
        "chained",
        "awaited",
        "choice",
        "logical",
        "alias",
        "rename",
        "write",
        "write-default",
        "spread-request",
        "defaults",
        "default-field",
        "assigned",
        "alternative",
        "slice",
        "spread",
        "closure",
        "methods",
    ] {
        let root = fixture(&format!("inline-flow-{case}"));
        for filters in [vec![], vec!["goods.js".into()]] {
            let report = analyze_project(&root, None, &filters).unwrap();
            let warnings: Vec<_> = report
                .diagnostics
                .iter()
                .map(|d| d.message.as_str())
                .collect();
            let expected = (case != "methods").then_some("Cannot resolve CommonJS router export");
            assert_eq!(warnings, expected.as_slice(), "{case} {filters:?}");
        }
    }
}
