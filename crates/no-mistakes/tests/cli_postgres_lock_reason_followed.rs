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
            let lines = |file: &str| {
                let mut lines: Vec<u64> = reports["report"]["report"]["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|finding| finding["file"] == file)
                    .map(|finding| finding["line"].as_u64().unwrap())
                    .collect();
                lines.sort_unstable();
                lines
            };
            // Later calls in one transaction are judged as the first one is.
            assert_eq!(
                lines("src/two-calls.mts"),
                [24, 30, 39, 48, 54, 60, 65, 66, 73, 86]
            );
            // The other lines only commit, release, test or name a savepoint.
            assert_eq!(
                lines("src/executor-uses.mts"),
                [62, 67, 72, 77, 82, 87, 92, 97, 134, 139]
            );
        },
    );
}
