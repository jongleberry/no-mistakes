//! SQL built from closed sets of constants: tuple indexes, imported records,
//! helper arguments, filtered imported rows, filtered list joins, unused
//! re-exports, joins inside query helpers and arguments past the variant
//! limit. Each proven form sits beside
//! twins that must stay unproven.

use super::check_json_snapshot;
use std::path::PathBuf;

#[test]
fn postgres_sql_closed_values_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/sql-closed-values");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_sql_closed_values",
        &[
            ("verdicts", root.clone(), root.join(".no-mistakes.yml")),
            // The files `demos.yml` includes, with the rules that show each row.
            ("demos", root.clone(), root.join("demos.yml")),
            // The rows a truthiness filter keeps, named by table.
            ("truthy", root.clone(), root.join("truthy.yml")),
            // Helper arguments at and past the variant limit.
            (
                "capped",
                root.clone(),
                root.join("issue-8663/predicates.yml"),
            ),
            // Literal arms beside arguments past the variant limit.
            (
                "literal-arms",
                root.clone(),
                root.join("issue-8663/assertions.yml"),
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );

    // Interpolated table names belong to the SQL helper, even when the
    // caller joins multiple expansions of that helper into one expression.
    let helper_lines: Vec<_> = reports["demos"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| {
            row["file"] == "issue-8594/demo.mts" && row["rule"] == "postgres-required-predicates"
        })
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(helper_lines, [5, 5]);

    let verdicts = reports["verdicts"]["report"]["sqlVerdicts"]
        .as_array()
        .unwrap();
    // Proven and unproven statements in each file.
    let count = |file: &str| {
        let of_file = verdicts.iter().filter(|v| v["file"] == file);
        let proven = of_file
            .clone()
            .filter(|v| v["status"] == "proven-clear")
            .count();
        (proven, of_file.count() - proven)
    };
    for (file, expected) in [
        ("issue-8565/asserted-index.mts", (0, 1)),
        ("issue-8565/cast-index.mts", (0, 1)),
        ("issue-8565/computed-index.mts", (0, 1)),
        ("issue-8565/escaped-import.mts", (0, 1)),
        ("issue-8565/forms.mts", (4, 5)),
        ("issue-8565/mutated-import.mts", (0, 1)),
        ("issue-8565/pushed.mts", (0, 1)),
        ("issue-8565/row-written.mts", (0, 1)),
        ("issue-8565/unguarded.mts", (0, 1)),
        ("issue-8565/widened-import.mts", (0, 1)),
        ("issue-8565/written.mts", (0, 1)),
        ("issue-8568/annotated.mts", (1, 0)),
        ("issue-8568/computed.mts", (0, 1)),
        ("issue-8568/exporter-write.mts", (0, 1)),
        ("issue-8568/field-guarded.mts", (0, 1)),
        ("issue-8568/field-refused-read.mts", (0, 1)),
        ("issue-8568/field-refused.mts", (1, 0)),
        ("issue-8568/field-resolved-read.mts", (1, 0)),
        ("issue-8568/field-resolved.mts", (1, 0)),
        ("issue-8568/field-unresolved-read.mts", (0, 1)),
        ("issue-8568/field-unresolved.mts", (1, 0)),
        ("issue-8568/importer-write.mts", (0, 1)),
        ("issue-8568/let-record.mts", (0, 1)),
        ("issue-8568/list-passed.mts", (0, 1)),
        ("issue-8568/local-write.mts", (0, 1)),
        ("issue-8568/missing-field.mts", (0, 1)),
        ("issue-8568/mixed.mts", (1, 0)),
        ("issue-8568/nested.mts", (0, 1)),
        ("issue-8568/passed.mts", (0, 1)),
        ("issue-8568/relayed.mts", (1, 0)),
        ("issue-8568/row-passed.mts", (0, 1)),
        ("issue-8568/row-written.mts", (0, 1)),
        ("issue-8568/spread.mts", (0, 1)),
        ("issue-8568/strings-filter.mts", (0, 1)),
        ("issue-8568/strings-find-barrel.mts", (1, 0)),
        ("issue-8568/strings-find-mixed.mts", (1, 0)),
        ("issue-8568/strings-find.mts", (1, 0)),
        ("issue-8568/strings-index.mts", (1, 0)),
        ("issue-8568/third-party.mts", (0, 1)),
        ("issue-8571/forms.mts", (2, 4)),
        ("issue-8585/callback-leaks.mts", (0, 1)),
        ("issue-8585/callback-writes.mts", (0, 1)),
        ("issue-8585/config-write.mts", (0, 1)),
        ("issue-8585/demo.mts", (1, 0)),
        ("issue-8585/direct.mts", (1, 0)),
        ("issue-8585/exporter-write.mts", (0, 1)),
        ("issue-8585/filtered-passed.mts", (0, 1)),
        ("issue-8585/filtered-write.mts", (0, 1)),
        ("issue-8585/literal.mts", (1, 0)),
        ("issue-8585/negated.mts", (1, 0)),
        ("issue-8585/none-enabled.mts", (0, 1)),
        ("issue-8585/open-config.mts", (0, 1)),
        ("issue-8585/third-party.mts", (0, 1)),
        ("issue-8585/unbound.mts", (0, 1)),
        ("issue-8594/demo.mts", (1, 0)),
        ("issue-8594/copy-written.mts", (0, 1)),
        ("issue-8594/find-after.mts", (0, 1)),
        ("issue-8594/find-inside.mts", (1, 0)),
        ("issue-8594/find-returned.mts", (1, 0)),
        ("issue-8594/forms.mts", (3, 11)),
        ("issue-8594/index-after.mts", (0, 1)),
        ("issue-8594/index-inside.mts", (1, 0)),
        ("issue-8594/index-returned.mts", (1, 0)),
        ("issue-8594/indexed-filter.mts", (0, 1)),
        ("issue-8594/long-list.mts", (0, 1)),
        ("issue-8594/written.mts", (0, 1)),
        ("issue-8616/bare-join-imported.mts", (1, 0)),
        ("issue-8616/bare-join.mts", (1, 0)),
        ("issue-8616/join-clean.mts", (1, 0)),
        ("issue-8616/join-effect-statement.mts", (0, 1)),
        ("issue-8616/join-effect.mts", (0, 1)),
        ("issue-8616/open-join.mts", (0, 1)),
        ("issue-8616/unused-queries.mts", (1, 0)),
        ("issue-8616/written-queries.mts", (0, 1)),
        ("issue-8663/at-limit.mts", (1, 0)),
        ("issue-8663/branches-interpolated.mts", (0, 1)),
        ("issue-8663/branches-unused.mts", (1, 0)),
        ("issue-8663/interpolated.mts", (0, 1)),
        ("issue-8663/literal-arms-over-interpolated.mts", (0, 1)),
        ("issue-8663/literal-arms-over.mts", (1, 0)),
        ("issue-8663/literal-arms.mts", (0, 1)),
        ("issue-8663/narrow-kept.mts", (2, 0)),
        ("issue-8663/same-binding.mts", (1, 0)),
        ("issue-8663/ternary-interpolated.mts", (0, 1)),
        ("issue-8663/ternary-table.mts", (1, 0)),
        ("issue-8663/ternary-unused.mts", (1, 0)),
        ("issue-8663/together-interpolated.mts", (0, 1)),
        ("issue-8663/together-unused.mts", (1, 0)),
        ("issue-8663/typed-table-interpolated.mts", (0, 1)),
        ("issue-8663/typed-table.mts", (1, 0)),
        ("issue-8663/unrecognized.mts", (0, 3)),
        ("issue-8663/unused.mts", (1, 0)),
        ("issue-8663/wide-dropped.mts", (0, 1)),
    ] {
        assert_eq!(count(file), expected, "{file}");
    }
}

#[test]
fn finite_recovery_sql_verdicts() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/finite-recovery");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_finite_recovery",
        &[("finite", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
    let rows = reports["finite"]["report"]["sqlVerdicts"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 7);
    for row in rows {
        match row["file"].as_str().unwrap() {
            "simple.mts" | "lookup.mts" | "pure-query.mts" | "forwarded-query.mts" => {
                assert_eq!(row["status"], "proven-clear", "{row}");
                assert_eq!(row["evidence"], "exhaustive-union", "{row}");
            }
            "partial.mts" | "changed-query.mts" | "unknown-query.mts" => {
                assert_eq!(row["status"], "abstain", "{row}");
            }
            file => panic!("unexpected verdict for {file}"),
        }
    }
}
