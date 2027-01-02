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
                        finding["line"].as_u64().unwrap(),
                        message.contains("missing both"),
                    )
                })
                .collect::<Vec<_>>();
            found.sort_unstable();
            assert_eq!(
                found,
                [
                    ("src/append-constant-bare.ts", 4, false),
                    ("src/append-constant-bare.ts", 8, false),
                    ("src/append-constant-unread.ts", 6, false),
                    ("src/append-constant-unread.ts", 7, false),
                    // The imported tagged constant is declared outside the function.
                    ("src/append-constant-unread.ts", 19, false),
                    ("src/callback-body.ts", 8, false),
                    ("src/chain-comment-bare.ts", 7, false),
                    ("src/enclosing-function.ts", 7, false),
                    ("src/helper-bare.ts", 14, false),
                    ("src/if-branches.ts", 7, false),
                    ("src/if-branches.ts", 9, false),
                    ("src/imported-append-bare.ts", 6, false),
                    ("src/later-append-bare.ts", 7, false),
                    ("src/local-append-bare.ts", 8, false),
                    ("src/object-arrow.ts", 8, false),
                    ("src/other-statement.ts", 8, false),
                    ("src/unlabelled.ts", 7, true),
                ],
                "{findings:?}"
            );
        },
    );
}
