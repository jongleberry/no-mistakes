use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn forbidden_calls_swift_call_identity_json_matches_snapshot() {
    let cases = [
        "direct",
        "transitive",
        "same-name",
        "construct",
        "calls-only",
        "suppressed",
        "unknown",
        "ignore",
        "file",
        "glob",
        "disabled",
        "mixed",
        "conflicting",
        "unconfigured",
        "missing",
        "missing-target",
        "outside",
        "manifest-only",
        "missing-package",
        "spelling",
        "syntax",
        "unanalyzable-ignore",
        "syntax-ignore",
        "ts-only",
        "mixed-glob",
        "module-root",
    ]
    .map(|name| {
        let directory = if name == "suppressed" {
            name
        } else {
            "fixture"
        };
        let fixture = rules_path("forbidden-calls", "swift-call-identity", directory);
        (
            name,
            fixture.clone(),
            fixture.join(format!("configs/{name}.yml")),
        )
    });
    assert_saved_fixture("forbidden_calls_swift_call_identity", &cases);
}
