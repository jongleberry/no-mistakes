use std::path::PathBuf;

#[test]
fn cli_parity_document_wrappers_accept_inline_plan_values() {
    let plan = serde_json::json!({
        "selected_tests": [
            {
                "test_file": "tests/app.test.ts",
                "confidence": "high",
                "reasons": [
                    {
                        "changed_file": "src/app.ts",
                        "path": ["src/app.ts", "tests/app.test.ts"],
                        "via": ["Test"]
                    }
                ]
            }
        ],
        "warnings": [],
        "fallback_triggered": false,
        "fallback_reason": null
    });
    let options = serde_json::json!({ "planJson": plan }).to_string();

    let comment = crate::cli_parity::tests_comment_markdown_impl(crate::options::test_json_arg(
        options.clone(),
    ))
    .expect("inline plan should render markdown");
    assert!(comment.contains("tests/app.test.ts"));

    let graph =
        crate::cli_parity::tests_graph_json_impl(crate::options::test_json_arg(options.clone()))
            .expect("inline plan should render graph JSON");
    assert!(graph.contains("\"nodes\""));
    assert!(graph.contains("src/app.ts"));

    let mermaid =
        crate::cli_parity::tests_graph_mermaid_impl(crate::options::test_json_arg(options))
            .expect("inline plan should render Mermaid");
    assert!(mermaid.contains("graph TD"));
}

#[test]
fn cli_parity_document_errors_match_the_cli_for_invalid_and_missing_plans() {
    use no_mistakes::tests::{comment, graph, CommentArgs, GraphArgs, GraphFormat};
    use serde_json::json;

    let fixture = PathBuf::from_iter([
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "fixtures",
        "node-api",
        "planning-parity",
    ]);
    for name in ["fern.ts", "missing-plan.json"] {
        let plan = fixture.join(name);
        let options = json!({"plan": plan});
        let comment_error = comment::run(CommentArgs {
            plan: plan.clone(),
            out: None,
        })
        .unwrap_err();
        let graph_error = graph::run(GraphArgs {
            plan,
            format: GraphFormat::Json,
            out: None,
        })
        .unwrap_err();
        let error = crate::tests_comment_markdown_impl(options.clone()).unwrap_err();
        assert_eq!(error.reason, format!("{comment_error:#}"));
        for render in [
            crate::tests_graph_json_impl,
            crate::tests_graph_mermaid_impl,
        ] {
            let error = render(options.clone()).unwrap_err();
            assert_eq!(error.reason, format!("{graph_error:#}"));
        }
    }
}

#[test]
fn cli_parity_document_wrappers_cover_string_plan_and_required_input() {
    let raw_plan = serde_json::json!({
        "selected_tests": [],
        "warnings": [],
        "fallback_triggered": true,
        "fallback_reason": "coverage validation"
    })
    .to_string();
    let options = serde_json::json!({ "planJson": raw_plan }).to_string();

    let comment =
        crate::cli_parity::tests_comment_markdown_impl(crate::options::test_json_arg(options))
            .expect("string plan JSON should render markdown");
    assert!(comment.contains("Fallback Triggered"));

    let error = crate::cli_parity::tests_graph_json_impl(crate::options::test_json_arg(
        serde_json::json!({}),
    ))
    .expect_err("plan input is required");
    assert!(error.reason.contains("plan or planJson is required"));

    let error = crate::cli_parity::tests_graph_mermaid_impl(crate::options::test_json_arg(
        "{}".to_string(),
    ))
    .expect_err("plan input is required");
    assert!(error.reason.contains("plan or planJson is required"));
}
