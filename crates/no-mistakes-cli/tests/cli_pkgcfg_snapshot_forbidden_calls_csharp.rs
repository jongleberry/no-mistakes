use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn forbidden_calls_csharp_call_identity_json_matches_snapshot() {
    let fixture = rules_path("forbidden-calls", "csharp-call-identity", "fixture");
    let cases = [
        "direct",
        "syntax",
        "ignore",
        "unconfigured",
        "file",
        "disabled",
        "transitive",
        "suppressed",
        "unknown",
        "same-name",
        "mixed",
        "conflicting",
        "spelling",
        "missing",
        "missing-target",
        "construct",
        "branches",
        "bindings",
        "imports",
        "this",
        "base",
        "unrelated",
        "missing-project",
        "missing-solution",
        "outside",
    ]
    .map(|name| {
        let fixture = if name == "suppressed" {
            rules_path("forbidden-calls", "csharp-call-identity", "suppressed")
        } else {
            fixture.clone()
        };
        (
            name,
            fixture.clone(),
            fixture.join(format!("configs/{name}.yml")),
        )
    });
    assert_saved_fixture("forbidden_calls_csharp_call_identity", &cases);
}
