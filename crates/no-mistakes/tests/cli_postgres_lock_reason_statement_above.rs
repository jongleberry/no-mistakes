use super::check_json_snapshot::{assert_saved_fixture_checked, rules_path};

#[test]
fn postgres_lock_reason_statement_above_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "statement-above");
    let cases = [(
        "statement-above",
        root.clone(),
        root.join(".no-mistakes.yml"),
    )];
    assert_saved_fixture_checked(
        "postgres_lock_reason_statement_above",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            let findings = reports["statement-above"]["report"]["rules"]
                .as_array()
                .unwrap();
            let mut found = findings
                .iter()
                .map(|finding| {
                    let message = finding["message"].as_str().unwrap();
                    (
                        finding["file"].as_str().unwrap(),
                        message.contains("missing both"),
                    )
                })
                .collect::<Vec<_>>();
            found.sort_unstable();
            assert_eq!(
                found,
                [
                    ("src/helper-bare.ts", false),
                    ("src/other-statement.ts", false),
                    ("src/unlabelled.ts", true),
                ],
                "{findings:?}"
            );
        },
    );
}
