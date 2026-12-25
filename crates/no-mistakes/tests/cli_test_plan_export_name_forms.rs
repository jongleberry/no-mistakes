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
    // React's `cache` defers the function, so those routes name the export.
    // `withLog` calls its argument while the module loads, so `/v1/wrapped`
    // keeps every importer. A namespace import and a computed member still
    // cannot name one export.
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
            "e2e/community-news.spec.ts",
            "e2e/community.spec.ts",
            "e2e/computed.spec.ts",
            "e2e/namespace.spec.ts",
            "e2e/wrapped.spec.ts",
        ]
    );
    assert_eq!(
        reason_hop(&wrapped, "e2e/wrapped.spec.ts"),
        "web/http/communities.ts"
    );
    assert!(wrapped["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| warning["type"] != "playwright-backend-unreachable"));
}

#[test]
fn changed_client_file_keeps_importers_of_the_mixed_module() {
    // The fixture has no pure barrel. `my.ts` re-exports `createCategory` and
    // also defines `updateProfile`. Pages that import another name still load
    // `categories.ts`. Exact equality keeps community and election specs out.
    // `export-name-client-barrel` is the same shape beside an unrelated barrel.
    let plan = plan_changed("web/http/categories.ts");
    assert_eq!(
        selected(&plan),
        [
            "e2e/boot.spec.ts",
            "e2e/category.spec.ts",
            "e2e/profile-calls.spec.ts",
            "e2e/profile.spec.ts",
            "e2e/push-calls.spec.ts",
            "e2e/push.spec.ts",
            "e2e/star.spec.ts",
        ]
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| warning["type"] != "playwright-backend-unreachable"));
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

#[test]
fn type_only_import_does_not_select_another_export() {
    // `import("./elections").VoteChoice` names a type. A runtime route reached
    // through clearVote or castVote does not select that page. A runtime
    // import() of the module still does.
    let clear = plan_changed("backend/election-clear.ts");
    assert_eq!(
        selected(&clear),
        ["e2e/ballot.spec.ts", "e2e/clear.spec.ts"]
    );
    assert_eq!(
        reason_node(&clear, "e2e/ballot.spec.ts", 2),
        "web/types/ballot.ts"
    );
    let cast = plan_changed("backend/election-cast.ts");
    assert_eq!(selected(&cast), ["e2e/ballot.spec.ts", "e2e/cast.spec.ts"]);
    let vote = dependents("web/http/elections.ts#VoteChoice");
    assert_eq!(
        via_of(&vote, "web/types/posts.ts"),
        ["type-import".to_string()]
    );
    assert_eq!(
        via_of(&vote, "web/types/ballot.ts"),
        ["type-import".to_string()]
    );
    let clear_symbol = dependents("web/http/elections.ts#clearVote");
    assert!(via_of(&clear_symbol, "web/types/posts.ts").is_empty());
    assert_eq!(
        via_of(&clear_symbol, "web/types/ballot.ts"),
        ["dynamic-import".to_string()]
    );
}

fn dependents(target: &str) -> Value {
    let output = run(&["dependents", target, "--root", &root(), "--format", "json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn via_of(report: &Value, path: &str) -> Vec<String> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == path)
        .map(|file| {
            file["via"]
                .as_array()
                .unwrap()
                .iter()
                .map(|kind| kind.as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}
