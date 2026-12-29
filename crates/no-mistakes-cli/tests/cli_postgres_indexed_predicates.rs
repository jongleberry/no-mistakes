use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_indexed_predicates_snapshot() {
    let rule = "postgres-indexed-predicates";
    let cases = [
        "stage1", "stage2", "stage3", "cases", "catalog", "missing", "empty", "unknown",
    ]
    .map(|case| {
        let dir = if case.starts_with("stage") || matches!(case, "missing" | "empty" | "unknown") {
            "stages"
        } else {
            case
        };
        (
            case,
            rules_path(rule, "fixture", dir),
            rules_path(rule, "configs", &format!("{case}.yml")),
        )
    });
    assert_saved_fixture("postgres_indexed_predicates", &cases);
    let printed = [(
        "printed",
        rules_path(rule, "fixture", "printed"),
        rules_path(rule, "configs", "printed.yml"),
    )];
    assert_saved_fixture("postgres_indexed_predicates_printed", &printed);
    let regressions = ["review", "round2", "having"].map(|name| {
        (
            name,
            rules_path(rule, "fixture", name),
            rules_path(rule, "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("postgres_indexed_predicates_regressions", &regressions);
}

#[test]
fn postgres_indexed_predicates_matrix() {
    use super::check_json_snapshot::assert_saved_fixture_checked;
    let rule = "postgres-indexed-predicates";
    let root = rules_path(rule, "fixture", "matrix");
    let expected: Vec<[String; 9]> =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let positions = [
        "direct.sql",
        "derived.sql",
        "cte.sql",
        "union.sql",
        "table.sql",
        "update.sql",
        "delete.sql",
    ];
    assert_eq!(expected.len(), 18 * 10);
    for file in positions {
        let sql = std::fs::read_to_string(root.join(file)).unwrap();
        assert_eq!(sql.lines().count(), expected.len(), "{file}");
    }
    let cases = [("matrix", root, rules_path(rule, "configs", "matrix.yml"))];
    assert_saved_fixture_checked(
        "postgres_indexed_predicates_matrix",
        &cases,
        &[],
        false,
        &[],
        &mut |document| {
            let findings = &mut document["matrix"]["report"]["rules"];
            let mut actual = vec![["C"; 7]; expected.len()];
            for finding in findings.as_array().unwrap() {
                let file = finding["file"].as_str().unwrap();
                let column = positions.iter().position(|p| *p == file).unwrap();
                let line = finding["line"].as_u64().unwrap() as usize;
                let cell = &mut actual[line - 1][column];
                assert_eq!(*cell, "C", "duplicate at {file}:{line}");
                assert_eq!(finding["rule"], rule);
                *cell = if finding["target"] == "unanalyzable" {
                    "U"
                } else {
                    "M"
                };
            }
            for (i, row) in expected.iter().enumerate() {
                assert_eq!(
                    &row[2..],
                    actual[i],
                    "{} / {} at line {}",
                    row[0],
                    row[1],
                    i + 1
                );
            }
            // Keep a compact snapshot after checking every cell and job-count parity.
            *findings =
                serde_json::json!(actual.iter().map(|row| row.concat()).collect::<Vec<_>>());
        },
    );
}

#[test]
fn partial_index_term_order_preserves_missing_and_uncertain_verdicts() {
    let root = rules_path("postgres-indexed-predicates", "fixture", "term-order");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_indexed_predicates_term_order",
        &[("order", root.clone(), root.join("check.yml"))],
        &[],
        &[],
    );
    let mut outcomes = reports["order"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| {
            (
                rule["line"].as_u64().unwrap(),
                rule["target"] == "unanalyzable",
            )
        })
        .collect::<Vec<_>>();
    outcomes.sort_unstable();
    assert_eq!(outcomes, [(1, false), (2, false), (5, true), (6, true)]);
}
