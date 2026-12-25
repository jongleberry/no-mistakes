//! A finding stays on the line that inserts a constant's text, however many
//! lines the text has. Each file holds one way of inserting it.

use super::check_json_snapshot;
use std::path::PathBuf;

#[test]
fn postgres_expanded_line_positions_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/expanded-line-positions");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_expanded_line_positions",
        &[("cases", root.clone(), root.join("no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut found: Vec<_> = reports["cases"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().unwrap();
            (file, finding["line"].as_u64().unwrap())
        })
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            ("src/after-hole.mts", 12),
            ("src/append-and-helper-join.mts", 16),
            ("src/append-and-helper-join.mts", 28),
            ("src/array-join.mts", 27),
            ("src/array-join.mts", 31),
            ("src/array-join.mts", 47),
            ("src/array-join.mts", 55),
            ("src/array-join.mts", 63),
            ("src/changed-constant.mts", 12),
            ("src/composed-unmapped.mts", 25),
            ("src/composed-unmapped.mts", 27),
            ("src/composed-unmapped.mts", 31),
            ("src/composed-unmapped.mts", 39),
            ("src/composed-unmapped.mts", 55),
            ("src/composed-unmapped.mts", 63),
            ("src/concat-holed-template.mts", 14),
            ("src/concat-holed-template.mts", 22),
            ("src/concat-holed-template.mts", 44),
            ("src/concat-holed-template.mts", 54),
            ("src/concat-holed-template.mts", 67),
            ("src/concat-holed-template.mts", 81),
            // The append, then the call whose SQL is not fully known.
            ("src/conditional-append.mts", 20),
            ("src/conditional-append.mts", 21),
            ("src/conditional-hole.mts", 10),
            // `namespace-tail.mts` reads this member of the namespace import.
            ("src/constants.mts", 5),
            ("src/filtered-join.mts", 9),
            ("src/imported-tail.mts", 11),
            ("src/join-separator.mts", 9),
            ("src/literal-hole.mts", 5),
            ("src/local-hole.mts", 10),
            ("src/named-paster-join.mts", 9),
            ("src/nested-constant.mts", 12),
            ("src/object-member.mts", 9),
            ("src/object-member.mts", 14),
            ("src/pushed-separator.mts", 10),
            ("src/pushed-separator.mts", 20),
            // `imported-record.mts` reads this member from `record-constants.mts`.
            ("src/record-constants.mts", 2),
            ("src/two-holes.mts", 14),
            ("src/unchanged.mts", 7),
            ("src/unchanged.mts", 11),
            ("src/unchanged.mts", 19),
        ]
    );
}

#[test]
fn postgres_inserted_two_sites_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/inserted-two-sites");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_inserted_two_sites",
        &[
            ("max-zero", root.clone(), root.join("max-zero.yml")),
            ("max-one", root.clone(), root.join("max-one.yml")),
            ("exact", root.clone(), root.join("exact.yml")),
            ("inventory", root.clone(), root.join("inventory.yml")),
            ("ceiling", root.clone(), root.join("ceiling.yml")),
            ("no-ceiling", root.clone(), root.join("no-ceiling.yml")),
        ],
        &[],
        &[],
    );
    // Without `maxUnmarked`, each file has the findings it has with it.
    let by_file = |case: &str| {
        let mut files = std::collections::BTreeMap::new();
        for finding in reports[case]["report"]["rules"].as_array().unwrap() {
            let file = finding["file"].as_str().unwrap();
            if file.starts_with("src/") {
                *files.entry(file).or_insert(0) += 1;
            }
        }
        files
    };
    let without = by_file("no-ceiling");
    assert_eq!(without, by_file("ceiling"));
    for (file, expected) in [
        ("src/shared-reading.mts", 1),
        ("src/shared-invalid.mts", 1),
        ("src/shared-ux.mts", 1),
        ("src/shared-helper.mts", 1),
        ("src/shared.mts", 1),
        // Two locks on one line stay two findings.
        ("src/statements.mts", 2),
        ("src/ctes.mts", 2),
    ] {
        assert_eq!(without.get(file), Some(&expected), "{file}");
    }
    // Both ceilings are exceeded: two locks on one line are two locks.
    let count = |case: &str, rule: &str, file: &str| {
        reports[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] == rule && finding["file"] == file)
            .count()
    };
    for case in ["max-zero", "max-one"] {
        for file in ["src/statements.mts", "src/ctes.mts"] {
            let found = count(case, "postgres-lock-reason", file);
            assert_eq!(found, 2, "{case} {file}");
        }
        assert_eq!(count(case, "postgres-lock-reason", "src/marked.mts"), 0);
    }
    // Each ceiling is the real number of locks, so one counted twice fails.
    assert_eq!(reports["exact"]["exitCode"], 0);
    // Both rules agree, here without the inventory's new-site findings.
    let unmarked = |rule: &str, file: &str| {
        reports["max-zero"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] == rule && finding["file"] == file)
            .filter(|finding| {
                rule != "postgres-lock-inventory" || finding["target"] == "missing-reason-comment"
            })
            .count()
    };
    for (file, expected) in [
        ("src/optional.mts", 2),
        ("src/shifted.mts", 2),
        ("src/ternary.mts", 4),
        ("src/optconst.mts", 2),
        ("src/optlock.mts", 3),
        ("src/sameline.mts", 2),
        ("src/window-inside.mts", 0),
        ("src/window-outside.mts", 2),
        ("src/optbetween.mts", 0),
        ("src/optnewline.mts", 1),
        ("src/shared.mts", 1),
    ] {
        for rule in ["postgres-lock-reason", "postgres-lock-inventory"] {
            assert_eq!(unmarked(rule, file), expected, "{rule} {file}");
        }
    }
    // The keys in the saved baseline still match, so no site is new or gone.
    // Only the locks with no reason are left to report.
    let mut left: Vec<_> = reports["inventory"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            let target = finding["target"].as_str().unwrap();
            (finding["file"].as_str().unwrap(), target)
        })
        .collect();
    left.sort_unstable();
    assert_eq!(
        left,
        [
            ("src/helpertwo.mts", "missing-reason-comment"),
            ("src/helpertwo.mts", "missing-reason-comment"),
            ("src/optnewline.mts", "missing-reason-comment"),
        ]
    );
}
