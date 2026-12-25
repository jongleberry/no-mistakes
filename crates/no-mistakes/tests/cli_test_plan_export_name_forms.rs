use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-forms").to_str().unwrap().to_string()
}

fn plan_changed(changed: &str) -> Value {
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        changed,
        "--root",
        &root(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<String> {
    let mut specs: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    specs.sort();
    specs
}

fn reason_hop(plan: &Value, spec: &str) -> String {
    reason_node(plan, spec, 1)
}

fn reason_node(plan: &Value, spec: &str, index: usize) -> String {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == spec)
        .unwrap()["reasons"][0]["path"][index]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn wrapped_export_selects_only_its_importers() {
    // `cache` and `withLog` both pass the function as the first argument, so
    // each route names its export. A namespace import and a computed member
    // still cannot name one export.
    let community = plan_changed("backend/community.ts");
    assert_eq!(
        selected(&community),
        [
            "e2e/community.spec.ts",
            "e2e/computed.spec.ts",
            "e2e/namespace.spec.ts",
        ]
    );
    assert_eq!(
        reason_hop(&community, "e2e/community.spec.ts"),
        "web/http/communities.ts#getCommunity"
    );
    let news = plan_changed("backend/community-news.ts");
    assert_eq!(
        selected(&news),
        [
            "e2e/community-news.spec.ts",
            "e2e/computed.spec.ts",
            "e2e/namespace.spec.ts",
        ]
    );
    assert_eq!(
        reason_hop(&news, "e2e/community-news.spec.ts"),
        "web/http/communities.ts#getCommunityNews"
    );
    let wrapped = plan_changed("backend/wrapped.ts");
    assert_eq!(
        selected(&wrapped),
        [
            "e2e/computed.spec.ts",
            "e2e/namespace.spec.ts",
            "e2e/wrapped.spec.ts",
        ]
    );
    assert_eq!(
        reason_hop(&wrapped, "e2e/wrapped.spec.ts"),
        "web/http/communities.ts#getWrapped"
    );
}

#[test]
fn wrapper_that_receives_a_name_stays_whole_module() {
    let plan = plan_changed("backend/shared.ts");
    assert_eq!(
        selected(&plan),
        ["e2e/shared-alpha.spec.ts", "e2e/shared-beta.spec.ts"]
    );
    assert_eq!(
        reason_hop(&plan, "e2e/shared-alpha.spec.ts"),
        "web/http/shared-loader.ts"
    );
}

#[test]
fn named_reexport_leaves_by_that_name() {
    // `my.ts` re-exports each name and does not bind it. A page that imports
    // another name drops out. A local call, a load-time side effect, and
    // `export *` still select the whole module.
    let category = plan_changed("backend/category.ts");
    assert_eq!(
        selected(&category),
        [
            "e2e/boot.spec.ts",
            "e2e/category.spec.ts",
            "e2e/profile-calls.spec.ts",
            "e2e/push-calls.spec.ts",
            "e2e/star.spec.ts",
        ]
    );
    assert_eq!(
        reason_node(&category, "e2e/category.spec.ts", 2),
        "web/http/my.ts#createCategory"
    );
    assert_eq!(
        reason_node(&category, "e2e/profile-calls.spec.ts", 2),
        "web/http/my-calls.ts"
    );
    assert_eq!(
        reason_node(&category, "e2e/boot.spec.ts", 2),
        "web/http/boot.ts"
    );
    assert_eq!(
        reason_node(&category, "e2e/star.spec.ts", 2),
        "web/http/star.ts"
    );
    let push = plan_changed("backend/push.ts");
    assert_eq!(
        selected(&push),
        ["e2e/push-calls.spec.ts", "e2e/push.spec.ts"]
    );
    assert_eq!(
        reason_node(&push, "e2e/push.spec.ts", 2),
        "web/http/my.ts#getPushSubscriptions"
    );
}
