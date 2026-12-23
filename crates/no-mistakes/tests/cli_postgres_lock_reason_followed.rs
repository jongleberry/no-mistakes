use super::check_json_snapshot::{assert_saved_fixture_checked, rules_path};

#[test]
fn postgres_lock_reason_followed_helpers_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "followed-helpers");
    let cases = [
        ("advise", root.clone(), root.join(".no-mistakes.yml")),
        ("report", root.clone(), root.join("report.yml")),
        ("ignore", root.clone(), root.join("ignore.yml")),
        ("inventory", root.clone(), root.join("inventory.yml")),
    ];
    assert_saved_fixture_checked(
        "postgres_lock_reason_followed_helpers",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            assert_eq!(reports["report"]["exitCode"], 1, "{}", reports["report"]);
            let advised = reports["advise"]["report"]["advisories"]
                .as_array()
                .unwrap();
            assert!(
                advised
                    .iter()
                    .filter(|finding| finding["rule"] == "postgres-lock-reason")
                    .all(|finding| finding["file"] != "src/followed.mts"
                        && finding["file"] != "src/left-out.mts"),
                "{advised:?}"
            );
        },
    );
}
