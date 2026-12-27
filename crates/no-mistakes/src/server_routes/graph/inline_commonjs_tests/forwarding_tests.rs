use super::{analyze_project, fixture};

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
