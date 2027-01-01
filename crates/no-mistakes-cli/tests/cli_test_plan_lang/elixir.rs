use crate::common::{fixture, run, stdout};

#[test]
fn elixir_qualified_modules_trace_without_an_import() {
    let root = fixture("elixir-qualified-modules");
    let root = root.to_str().unwrap();
    let report = |args: &[&str]| {
        let output = run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let plan = report(&[
        "tests",
        "plan",
        "elixir",
        "--root",
        root,
        "--changed-file",
        "lib/shop/price.ex",
        // Inspect every reader even though this change reaches 24 of 28 tests.
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        [
            "test/shop/absolute_test.exs",
            "test/shop/alias_test.exs",
            "test/shop/capture_test.exs",
            "test/shop/chained_test.exs",
            "test/shop/conditional_test.exs",
            "test/shop/for_test.exs",
            "test/shop/full_test.exs",
            "test/shop/grouped_scope_test.exs",
            "test/shop/keyword_branch_test.exs",
            "test/shop/keyword_data_test.exs",
            "test/shop/keyword_options_test.exs",
            "test/shop/keyword_test.exs",
            "test/shop/prefix_test.exs",
            "test/shop/require_test.exs",
            "test/shop/root_alias_test.exs",
            "test/shop/root_import_test.exs",
            "test/shop/root_rename_test.exs",
            "test/shop/scoped_test.exs",
            "test/shop/space_test.exs",
            "test/shop/struct_test.exs",
            "test/shop/value_test.exs",
            "test/shop/with_else_test.exs",
            "test/shop/with_keywords_test.exs",
            "test/shop/with_test.exs",
        ]
    );
    let graph = report(&[
        "dependents",
        "lib/other/price.ex",
        "--relationship",
        "elixir",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert_eq!(
        graph["files"],
        serde_json::json!([
            {"path":"test/shop/grouped_test.exs","depth":1,"via":["elixir-import","elixir-ref"]},
            {"path":"test/shop/other_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/parentheses_test.exs","depth":1,"via":["elixir-ref"]}
        ])
    );
    let nested = report(&[
        "dependents",
        "lib/other/shop/price.ex",
        "--relationship",
        "elixir",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert_eq!(
        nested["files"],
        serde_json::json!([
            {"path":"test/shop/for_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/grouped_scope_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/grouped_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/redirected_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/scoped_test.exs","depth":1,"via":["elixir-ref"]},
            {"path":"test/shop/with_test.exs","depth":1,"via":["elixir-ref"]}
        ])
    );
}

#[test]
fn elixir_integration_test_plan_selects_tests_outside_test_dir() {
    let root = fixture("elixir-integration-test-plan");
    let root = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "plan",
        "elixir",
        "--root",
        root,
        "--changed-file",
        "lib/my_app/value.ex",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap();
    let selected: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        [
            "integration_test/my_app/value_test.exs",
            "lib/my_app/value_test.exs",
            "lib/test/inside_test.exs",
            "test/my_app/value_test.exs"
        ],
        "{report}"
    );
}
