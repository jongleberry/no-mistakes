use super::check_json_snapshot::{assert_saved_fixture_checked, rules_path};

#[path = "cli_postgres_lock_reason_copied_transaction.rs"]
mod copied_transaction;

#[path = "cli_postgres_lock_reason_copied_options_refresh.rs"]
mod copied_options_refresh;

// Positional callers of `takenFree`, `takenLocked` and both `destructured` ones.
const TYPE_WRONG_OPTIONS: &[u64] = &[61, 71, 112, 120];
const TYPE_WRONG_QUERY: &[u64] = &[];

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

            // Every shape that can be SQL, at the call: each has its comment there.
            assert_eq!(
                lines("src/arguments-reported.mts"),
                [
                    20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, // direct
                    47, 48, 49, 50, 51, 52, 53, 55, // held in a name
                    61, 62, 63, 64, 65, 66, 67, 68, // imported
                    73, 81, // parameter default, `this`
                    103, 104, 105, 106, 107, 108, // class statics
                    119, 120, 121, // written through a cast
                    132, 133, // pushed or assigned through a cast
                ]
            );
            assert_eq!(lines("src/arguments-quiet.mts"), [] as [u64; 0]);
            // `repo.claim`, `adapter.lock` and `save({ query })`, each alone.
            assert_eq!(lines("src/lone-calls.mts"), [10, 17, 22]);
            // The same shapes inside a helper, reported at the caller. Line 66
            // passes nothing that can be SQL. Line 70 is a lock without a reason
            // inside a callback, which an option label does not hide.
            assert_eq!(
                lines("src/helper-callers.mts"),
                [22, 26, 30, 34, 38, 42, 46, 50, 54, 58, 62, 70, 74]
            );
            assert_eq!(lines("src/helper-arguments.mts"), [] as [u64; 0]);

            // A bare lock is reported where it is written (10); a call keeps its
            // advisory where no check reads the lock (the calls from 77 on).
            // Spread-built objects with followed leaves (53, 65, 121, 210) are quiet.
            assert_eq!(lines("src/built-leaves.mts"), [10]);
            assert_eq!(
                lines("src/built-once.mts"),
                [77, 81, 85, 89, 125, 129, 133, 152, 156, 202, 206, 214, 218, 222, 226]
            );
            // Nothing proves what receives the value, or keeps it as a value.
            assert_eq!(lines("src/value-only.mts"), [83, 87, 91, 95, 99, 103]);
            // 14, 54, 84, 163 and 171 are bare locks; the rest is SQL not read
            // in full, SQL not written at the call (131, 133), a function that
            // is not declared (158), or a helper whose transaction is proven
            // only at its caller, as for an executor's own call (184, 188).
            assert_eq!(
                lines("src/library-sql.mts"),
                [14, 41, 45, 54, 63, 84, 131, 133, 158, 163, 171, 184, 188]
            );
            // Every inventory line of the file: the locks, and the SQL it could
            // not read. No option, label, key, row, object or constant is here.
            let mut inventory: Vec<u64> = reports["inventory"]["report"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|finding| finding["file"] == "src/library-sql.mts")
                .map(|finding| finding["line"].as_u64().unwrap())
                .collect();
            inventory.sort_unstable();
            assert_eq!(inventory, [14, 18, 21, 54, 59, 84, 163, 171, 180, 184]);

            // Spread-built objects passed to followed leaves (51) are quiet;
            // unreasoned locks (56), unread callbacks (61, 66), and returned
            // `.query` members (71, 76) are reported.
            assert_eq!(lines("src/built-as-before.mts"), [56, 61, 66, 71, 76]);
            assert_eq!(lines("src/spread-options.mts"), [26, 31, 36]);

            // The quiet uses stay quiet in the function that opens the transaction.
            assert_eq!(lines("src/opened-quiet.mts"), [46]);
            // A subpath of the library module is the library.
            assert_eq!(lines("src/library-subpath.mts"), [9, 27, 37, 42]);
            // Every form of the argument, with both kinds of caller. A lock-free
            // statement is never incomplete where the caller type-checks: an
            // options object for `library-options.mts`, the transaction for
            // `library-query.mts`. What is left comes from a caller that does not.
            for (file, incomplete) in [
                ("src/library-options.mts", TYPE_WRONG_OPTIONS),
                ("src/library-query.mts", TYPE_WRONG_QUERY),
            ] {
                let mut found: Vec<u64> = reports["inventory"]["report"]["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|finding| finding["file"] == file)
                    .filter(|finding| finding["message"].as_str().unwrap().contains("incomplete"))
                    .map(|finding| finding["line"].as_u64().unwrap())
                    .collect();
                found.sort_unstable();
                assert_eq!(found, incomplete, "{file}");
            }

            // A plain built object is judged like the same literal written inline.
            for (case, section) in [
                ("report", "rules"),
                ("advise", "advisories"),
                ("inventory", "rules"),
            ] {
                let found = |file: &str| {
                    let mut lines: Vec<u64> = reports[case]["report"][section]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|finding| finding["file"] == file)
                        .map(|finding| finding["line"].as_u64().unwrap())
                        .collect();
                    lines.sort_unstable();
                    lines
                };
                assert_eq!(found("src/built.mts"), found("src/inline.mts"), "{case}");
            }
        },
    );
}
