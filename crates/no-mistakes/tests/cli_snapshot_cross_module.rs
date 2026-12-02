use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn cross_module_check_json_snapshot() {
    let root = rules_path("cross-module", "fixture", "");
    let cases = [
        "definite", "default", "advise", "report", "ignore", "custom", "edges",
    ]
    .map(|policy| {
        (
            policy,
            root.clone(),
            rules_path("cross-module", "configs", &format!("{policy}.yml")),
        )
    });
    assert_saved_fixture("cross_module", &cases);
}
