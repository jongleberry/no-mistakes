use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan_changed(changed: &str) -> Value {
    let root = fixture("playwright-http-wrappers-barrel-edge-cases");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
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
