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
fn inline_commonjs_router_warns_when_a_wrapper_forwards_to_another_module() {
    for case in [
        "inline-forward",
        "inline-cjs-barrel",
        "inline-barrel",
        "inline-function-write",
        "inline-conditional-write",
        "inline-destructured",
        "inline-arguments",
        "inline-apply-arguments",
        "inline-apply",
        "inline-call",
        "inline-bind",
        "inline-named-callback",
        "inline-arrow-closure",
        "inline-closure",
        "inline-callback",
        "inline-promise",
        "inline-executor",
        "inline-nested-executor",
        "inline-object",
        "inline-array",
        "inline-class",
        "inline-getter",
        "inline-returned",
        "inline-assigned",
        "inline-exported",
        "inline-default",
        "inline-async",
        "inline-generator",
        "inline-tagged",
        "inline-tag-pair",
        "inline-constructor",
        "inline-let",
        "inline-var",
        "inline-body",
        "inline-bound",
        "inline-import",
        "inline-require-factory",
        "inline-import-factory",
        "inline-property",
        "inline-shadow",
        "inline-helper-arrow",
        "inline-helper-expression",
        "inline-helper-declaration",
        "inline-helper-nested",
        "inline-helper-rest",
        "inline-helper-chain",
        "inline-helper-recursive",
    ] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        assert_eq!(all.routes.len(), 1, "{case}");
        assert_eq!(all.routes[0].route, "/bolts");
        assert_eq!(all.diagnostics.len(), 1, "{case}");
        let warning = &all.diagnostics[0];
        assert_eq!(warning.file, "shop.js");
        assert_eq!(warning.line, 3);
        assert_eq!(warning.message, "Cannot resolve CommonJS router export");
        for file in ["shop.js", "wrap.js", "goods.js"] {
            let selected = analyze_project(&root, None, &[file.into()]).unwrap();
            assert_eq!(selected.diagnostics, all.diagnostics, "{case} {file}");
            if file == "goods.js" {
                assert_eq!(selected.routes, all.routes);
            } else {
                assert!(selected.routes.is_empty());
            }
        }
    }
}

#[test]
fn inline_commonjs_router_skips_middleware_that_answers_or_calls_next() {
    for case in [
        "inline-next",
        "inline-var-next",
        "inline-logging",
        "inline-helper-next",
        "inline-helper-inner",
        "inline-helper-answer",
    ] {
        let root = fixture(case);
        for filters in [vec![], vec!["goods.js".into()]] {
            let report = analyze_project(&root, None, &filters).unwrap();
            assert!(report.diagnostics.is_empty(), "{case}");
            assert_eq!(report.routes.len(), 1);
            assert_eq!(report.routes[0].route, "/market/bolts");
        }
    }
}

#[test]
fn inline_commonjs_router_tracks_both_possible_children_of_a_wrapper() {
    for case in ["inline-choice", "inline-write-choice"] {
        let root = fixture(case);
        let all = analyze_project(&root, None, &[]).unwrap();
        assert_eq!(all.routes.len(), 2);
        assert_eq!(all.diagnostics.len(), 1);
        assert_eq!(
            all.diagnostics[0].message,
            "Cannot resolve CommonJS router export"
        );
        for (file, path) in [("goods.js", "/bolts"), ("other.js", "/tools")] {
            let selected = analyze_project(&root, None, &[file.into()]).unwrap();
            assert_eq!(selected.routes.len(), 1);
            assert_eq!(selected.routes[0].route, path);
            assert_eq!(selected.diagnostics, all.diagnostics);
        }
    }
}

#[test]
fn inline_commonjs_router_warns_without_guessing_an_unknown_target() {
    for (case, wrapper) in [
        ("inline-unknown", "wrap.js"),
        ("inline-helper-cycle", "wrap.js"),
        ("inline-helper-unavailable", "wrap.ts"),
    ] {
        let root = fixture(case);
        for filters in [vec![], vec!["shop.js".into()], vec![wrapper.into()]] {
            let report = analyze_project(&root, None, &filters).unwrap();
            assert_eq!(report.diagnostics.len(), 1, "{case} {filters:?}");
            assert_eq!(
                report.diagnostics[0].message,
                "Cannot resolve CommonJS router export"
            );
        }
        let unrelated = analyze_project(&root, None, &["goods.js".into()]).unwrap();
        assert!(unrelated.diagnostics.is_empty());
        assert_eq!(unrelated.routes[0].route, "/bolts");
    }
}
