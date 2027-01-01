use super::tests::facts;
use super::{ResourceDiagnosticKind, ResourcePathBase};

#[test]
fn preserves_arrow_hoisting_assignment_invalidation_and_nested_object_scopes() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-review-regressions.ts"
    ));

    assert!(facts.diagnostics.is_empty());
    assert_eq!(facts.calls.len(), 9);
    assert_eq!(facts.calls[0].path.value, "nested.txt");
    assert_eq!(
        facts.calls[0].function_scope.as_deref(),
        Some("api/nested/load")
    );
    assert_eq!(facts.calls[1].path.value, "deep.txt");
    assert_eq!(
        facts.calls[1].function_scope.as_deref(),
        Some("api/nested/deeper/load")
    );
    for eager in [
        "eager-object.txt",
        "eager-nested-object.txt",
        "eager-static-field.txt",
    ] {
        assert_eq!(
            facts
                .calls
                .iter()
                .find(|call| call.path.value == eager)
                .and_then(|call| call.function_scope.as_deref()),
            None,
            "{eager} executes while the module initializes"
        );
    }
    assert_eq!(
        facts
            .calls
            .iter()
            .find(|call| call.path.value == "deferred-class-method.txt")
            .and_then(|call| call.function_scope.as_deref()),
        Some("PrivateCache/load")
    );
    assert_eq!(
        facts
            .calls
            .iter()
            .find(|call| call.path.value == "deferred-static-arrow.txt")
            .and_then(|call| call.function_scope.as_deref()),
        Some("PrivateCache/loadLater")
    );
    assert_eq!(
        facts
            .calls
            .iter()
            .find(|call| call.path.value == "deferred-static-function.txt")
            .and_then(|call| call.function_scope.as_deref()),
        Some("PrivateCache/loadFunction")
    );
    assert_eq!(
        facts
            .calls
            .iter()
            .find(|call| call.path.value == "deferred-instance-field.txt")
            .and_then(|call| call.function_scope.as_deref()),
        Some("PrivateCache")
    );
}

#[test]
fn supports_nested_require_aliases_and_named_url_constructor_bindings() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/binding-regressions-consumer.ts"
    ));
    let paths = facts
        .calls
        .iter()
        .map(|call| (call.path.value.as_str(), call.path.base.clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            (
                "resources/require-promises-alias.txt",
                ResourcePathBase::AnalysisRoot
            ),
            ("./resources/named-url.txt", ResourcePathBase::SourceModule),
            (
                "./resources/named-file-url.txt",
                ResourcePathBase::SourceModule
            ),
        ]
    );
    assert!(!facts
        .calls
        .iter()
        .any(|call| call.path.value.contains("shadowed-url")));
}

#[test]
fn only_grpc_relative_files_use_the_ordered_include_directories() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-proto-options.ts"
    ));
    let search = |name: &str| {
        ["..", "../..", ".", ".", "./schemas"]
            .map(|dir| format!("{dir}/{name}"))
            .to_vec()
    };
    let calls: Vec<_> = facts
        .calls
        .iter()
        .map(|call| {
            let paths = call
                .path
                .include_paths()
                .map(|path| path.value)
                .collect::<Vec<_>>();
            (call.path.value.as_str(), paths)
        })
        .collect();
    assert_eq!(
        calls,
        [
            (
                "a.proto",
                vec!["first/a.proto".to_string(), "second/a.proto".to_string()]
            ),
            (
                "b.proto",
                vec!["first/b.proto".to_string(), "second/b.proto".to_string()]
            ),
            ("c.proto", vec!["./schemas/c.proto".to_string()]),
            ("d.proto", vec!["schemas/d.proto".to_string()]),
            ("./absolute.proto", vec![]),
            ("empty.proto", vec![]),
            ("ordinary.proto", vec![]),
            ("pb.proto", vec![]),
            ("namespace.proto", vec![]),
            ("inline.proto", vec![]),
            ("root.proto", vec![]),
            (
                "local.proto",
                vec![
                    "./local.proto".to_string(),
                    "./local.proto".to_string(),
                    "local.proto".to_string()
                ]
            ),
            ("inline.proto", search("inline.proto")),
            ("saved.proto", search("saved.proto")),
        ]
    );
    assert_eq!(
        facts
            .diagnostics
            .iter()
            .map(|d| (d.kind, d.line))
            .collect::<Vec<_>>(),
        [11, 12, 13, 14, 15, 36, 37].map(|line| (ResourceDiagnosticKind::DynamicPath, line))
    );
}

#[test]
fn reader_arguments_follow_bindings_and_parameter_positions() {
    let result = facts(include_str!(
        "../../../../fixtures/test-plan/root-reader/variations.test.ts"
    ));
    let paths: Vec<_> = result
        .calls
        .iter()
        .map(|r| (r.line, r.path.value.as_str()))
        .collect();
    // Reachability drops the uncalled function's literal read after extraction.
    assert_eq!(
        paths,
        [
            (4, "assets/published.tf"),
            (5, "assets/second.tf"),
            (6, "assets/constant.tf"),
            (6, "assets/ignored.tf"),
            (18, "assets/ignored.tf"),
        ]
    );
    assert_eq!(
        result.calls[3].function_scope.as_deref(),
        Some("unusedCaller")
    );
    let warnings: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.kind, ResourceDiagnosticKind::DynamicPath);
            d.line
        })
        .collect();
    assert_eq!(warnings, [4, 6, 12]);
}
