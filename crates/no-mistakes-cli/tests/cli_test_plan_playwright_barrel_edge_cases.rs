use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan_changed(changed: &str) -> Value {
    let root = fixture("playwright-http-wrappers-barrel-edge-cases");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        changed,
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn handles_barrel_tracing_edge_cases() {
    let orders = plan_changed("backend/orders.ts");
    let inner = plan_changed("web/http/inner.ts");
    let boot = plan_changed("backend/boot.ts");
    let shadowed = plan_changed("backend/shadowed.ts");
    let default_only = plan_changed("backend/default-only.ts");

    assert_eq!(
        orders["groups"][0]["selected"],
        json!(["e2e/outer-orders.spec.ts", "e2e/unresolved.spec.ts"])
    );
    assert_eq!(
        inner["groups"][0]["selected"],
        json!(["e2e/outer-orders.spec.ts"])
    );
    assert_eq!(
        boot["groups"][0]["selected"],
        json!(["e2e/side-effect.spec.ts"])
    );
    assert_eq!(
        shadowed["groups"][0]["selected"],
        json!(["e2e/shadowed.spec.ts"])
    );
    assert_eq!(
        default_only["groups"][0]["selected"],
        json!(["e2e/default-only.spec.ts"])
    );

    let snapshot = json!({
        "orders": orders,
        "inner": inner,
        "boot": boot,
        "shadowed": shadowed,
        "default_only": default_only,
    });
    insta::assert_snapshot!(
        "playwright_http_barrel_edge_cases",
        serde_json::to_string_pretty(&snapshot).unwrap()
    );
}

#[test]
fn selects_spec_through_non_pure_barrel_module() {
    let root = fixture("playwright-non-pure-barrel");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--environment",
        "pullRequest",
        "--changed-file",
        "backend/changed.mts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["groups"][1]["selected"],
        json!(["e2e/migrate.spec.ts"])
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        json!([{
            "changed_file": "backend/changed.mts",
            "path": [
                "backend/changed.mts",
                "backend/runner.mts",
                "backend/migrate.mts",
                "e2e/helpers/fixtures.mts",
                "e2e/migrate.spec.ts",
            ],
            "via": ["dependency", "dependency", "dependency", "dependency"],
        }])
    );
    assert_eq!(plan["warnings"], json!([]));
}

#[test]
fn lazy_barrel_reads_keep_unknown_names_and_initializers() {
    let root = fixture("playwright-lazy-names");
    let selected = |changed: &str| {
        let output = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--full-suite-threshold",
            "off",
            "--format",
            "paths",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        stdout(&output)
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(selected("red.ts"), ["e2e/mixed.spec.ts", "e2e/red.spec.ts"]);
    assert_eq!(
        selected("blue.ts"),
        ["e2e/blue.spec.ts", "e2e/mixed.spec.ts"]
    );
    assert_eq!(
        selected("stamp.ts"),
        ["e2e/blue.spec.ts", "e2e/mixed.spec.ts", "e2e/red.spec.ts"]
    );
}
