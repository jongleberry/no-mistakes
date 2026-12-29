use crate::common::{run, stdout};
use serde_json::Value;
use std::path::PathBuf;

fn compact_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/compact-json")
        .join(name)
}

#[test]
fn compact_json_cli_covers_all_five_commands_without_changing_defaults() {
    let basic = compact_fixture("basic");
    let basic_str = basic.to_str().unwrap();

    // string-literals
    let std_lit = run(&[
        "string-literals",
        "a.mjs",
        "--root",
        basic_str,
        "--format",
        "json",
    ]);
    let cmp_lit = run(&[
        "string-literals",
        "a.mjs",
        "--root",
        basic_str,
        "--format",
        "compact-json",
    ]);
    assert!(
        std_lit.status.success(),
        "{}",
        String::from_utf8_lossy(&std_lit.stderr)
    );
    assert!(
        cmp_lit.status.success(),
        "{}",
        String::from_utf8_lossy(&cmp_lit.stderr)
    );
    let std_lit_json: Value = serde_json::from_str(&stdout(&std_lit)).unwrap();
    let cmp_lit_json: Value = serde_json::from_str(&stdout(&cmp_lit)).unwrap();
    assert!(std_lit_json.get("compactVersion").is_none());
    assert_eq!(std_lit_json["literals"].as_array().unwrap().len(), 3);
    assert_eq!(cmp_lit_json["compactVersion"], 1);
    assert_eq!(cmp_lit_json["literals"].as_array().unwrap().len(), 1);
    assert_eq!(
        cmp_lit_json["literals"][0]["items"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // flow
    let std_flow = run(&["flow", "c.mjs", "--root", basic_str, "--format", "json"]);
    let cmp_flow = run(&[
        "flow",
        "c.mjs",
        "--root",
        basic_str,
        "--format",
        "compact-json",
    ]);
    assert!(
        std_flow.status.success(),
        "{}",
        String::from_utf8_lossy(&std_flow.stderr)
    );
    assert!(
        cmp_flow.status.success(),
        "{}",
        String::from_utf8_lossy(&cmp_flow.stderr)
    );
    let std_flow_json: Value = serde_json::from_str(&stdout(&std_flow)).unwrap();
    let cmp_flow_json: Value = serde_json::from_str(&stdout(&cmp_flow)).unwrap();
    assert!(std_flow_json.get("compactVersion").is_none());
    assert!(std_flow_json["edges"][0]["from"].is_string());
    assert_eq!(cmp_flow_json["compactVersion"], 1);
    assert!(cmp_flow_json["edges"][0]["from"].is_u64());
    assert!(cmp_flow_json["edges"][0]["to"].is_u64());

    // resolve-check
    let std_res = run(&[
        "resolve-check",
        "c.mjs",
        "--root",
        basic_str,
        "--format",
        "json",
    ]);
    let cmp_res = run(&[
        "resolve-check",
        "c.mjs",
        "--root",
        basic_str,
        "--format",
        "compact-json",
    ]);
    assert!(
        std_res.status.success(),
        "{}",
        String::from_utf8_lossy(&std_res.stderr)
    );
    assert!(
        cmp_res.status.success(),
        "{}",
        String::from_utf8_lossy(&cmp_res.stderr)
    );
    let std_res_json: Value = serde_json::from_str(&stdout(&std_res)).unwrap();
    let cmp_res_json: Value = serde_json::from_str(&stdout(&cmp_res)).unwrap();
    assert!(std_res_json.get("compactVersion").is_none());
    assert_eq!(std_res_json["imports"][0]["computed"], false);
    assert!(std_res_json.get("unresolved").is_some());
    assert_eq!(cmp_res_json["compactVersion"], 1);
    assert!(cmp_res_json["imports"][0].get("computed").is_none());
    assert!(cmp_res_json.get("unresolved").is_none());

    // tests targets
    let std_tgt = run(&[
        "tests", "targets", "vitest", "a.mjs", "b.mjs", "c.mjs", "--root", basic_str, "--format",
        "json",
    ]);
    let cmp_tgt = run(&[
        "tests",
        "targets",
        "vitest",
        "a.mjs",
        "b.mjs",
        "c.mjs",
        "--root",
        basic_str,
        "--format",
        "compact-json",
    ]);
    assert!(
        std_tgt.status.success(),
        "{}",
        String::from_utf8_lossy(&std_tgt.stderr)
    );
    assert!(
        cmp_tgt.status.success(),
        "{}",
        String::from_utf8_lossy(&cmp_tgt.stderr)
    );
    let std_tgt_json: Value = serde_json::from_str(&stdout(&std_tgt)).unwrap();
    let cmp_tgt_json: Value = serde_json::from_str(&stdout(&cmp_tgt)).unwrap();
    assert!(std_tgt_json.get("compactVersion").is_none());
    assert!(std_tgt_json.get("messages").is_none());
    assert_eq!(cmp_tgt_json["compactVersion"], 1);
    assert!(cmp_tgt_json["messages"]["unmatched-test"].is_string());
    assert!(cmp_tgt_json["warnings"][0].get("message").is_none());

    // tests plan
    let plan_dir = compact_fixture("plan-warnings");
    let plan_str = plan_dir.to_str().unwrap();
    let std_plan = run(&[
        "tests",
        "plan",
        "vitest",
        "--changed-file",
        "dynamic.test.mjs",
        "--root",
        plan_str,
        "--format",
        "json",
    ]);
    let cmp_plan = run(&[
        "tests",
        "plan",
        "vitest",
        "--changed-file",
        "dynamic.test.mjs",
        "--root",
        plan_str,
        "--format",
        "compact-json",
    ]);
    assert!(
        std_plan.status.success(),
        "{}",
        String::from_utf8_lossy(&std_plan.stderr)
    );
    assert!(
        cmp_plan.status.success(),
        "{}",
        String::from_utf8_lossy(&cmp_plan.stderr)
    );
    let std_plan_json: Value = serde_json::from_str(&stdout(&std_plan)).unwrap();
    let cmp_plan_json: Value = serde_json::from_str(&stdout(&cmp_plan)).unwrap();
    assert!(std_plan_json.get("compactVersion").is_none());
    assert!(std_plan_json.get("messages").is_none());
    assert_eq!(cmp_plan_json["compactVersion"], 1);
    assert!(cmp_plan_json["messages"]["dynamic-resource-path"].is_string());
    assert!(cmp_plan_json["warnings"][0].get("message").is_none());
}

#[test]
fn compact_plan_keeps_comment_with_default_unlimited_and_exact_budgets() {
    let root = compact_fixture("plan-warnings");
    let render = |limit: Option<&str>| {
        let mut args = vec![
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "dynamic.test.mjs",
            "--full-suite-threshold",
            "off",
            "--include-comment",
            "--format",
            "compact-json",
        ];
        if let Some(limit) = limit {
            args.extend(["--report-size-limit", limit]);
        }
        let output = run(&args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        stdout(&output)
    };
    let raw = render(None);
    let plan: Value = serde_json::from_str(&raw).unwrap();
    assert!(!plan["comment"].as_str().unwrap().is_empty());
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(raw, render(Some("off")));
    let units = raw.trim_end().encode_utf16().count() + 1;
    assert_eq!(raw, render(Some(&units.to_string())));
}

#[test]
fn compact_saved_plan_restores_warnings_for_comment_graph_and_why() {
    let path = compact_fixture("saved-plan.json");
    let plan = path.to_str().unwrap();
    let comment = run(&["tests", "comment", plan]);
    assert!(
        comment.status.success(),
        "{}",
        String::from_utf8_lossy(&comment.stderr)
    );
    let markdown = stdout(&comment);
    assert!(markdown.contains("Dynamic path in dynamic.test.mjs at line 5"));
    assert!(markdown.contains("Dynamic path in other.test.mjs at line 9"));
    assert!(markdown.contains("Custom warning"));
    for args in [
        vec!["tests", "graph", plan, "--format", "json"],
        vec![
            "tests",
            "why",
            "dynamic.test.mjs",
            "--plan",
            plan,
            "--format",
            "json",
        ],
    ] {
        let output = run(&args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(stdout(&output).contains("source.mjs"));
    }
}
