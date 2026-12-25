use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::path::Path;

#[test]
fn postgres_uuid_predicates_on_declared_runtime_tables_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "runtime-inventory",
    );
    let cases = [
        ("max", ".no-mistakes.yml"),
        ("low", "low.yml"),
        ("strict", "strict.yml"),
        ("strict-low", "strict-low.yml"),
        ("strict-max-embedded", "strict-max-embedded.yml"),
        ("strict-join", "strict-join.yml"),
    ]
    .map(|(mode, config)| (mode, root.clone(), root.join(config)));
    assert_saved_fixture(
        "postgres_uuid_predicates_on_declared_runtime_tables",
        &cases,
    );
}

#[test]
fn postgres_uuid_predicate_on_replayed_cte_view_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "replayed-view-uuid",
    );
    assert_saved_fixture(
        "postgres_uuid_predicate_on_replayed_cte_view",
        &[(
            "migration_replay",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn postgres_uuid_predicate_on_runtime_table_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "runtime-tables",
    );
    assert_saved_fixture(
        "postgres_uuid_predicate_on_runtime_table",
        &[
            ("max", root.clone(), root.join(".no-mistakes.yml")),
            ("sibling", root.clone(), root.join("sibling.yml")),
            ("low", root.clone(), root.join("low.yml")),
            (
                "index_evidence",
                root.clone(),
                root.join("index-evidence.yml"),
            ),
            (
                "non_indexable",
                root.clone(),
                root.join("non-indexable.yml"),
            ),
        ],
    );
}

include!("cli_postgres_snapshot_transformed_uuid_predicates/access_paths.rs");

#[test]
fn postgres_no_transformed_uuid_predicates_check_json_snapshot() {
    let rule = "postgres-no-transformed-uuid-predicates";
    // These low/max pairs match: embedded_literals, custom_message, suppressed,
    // operand_pass, operand_positive, operand_ts, aggregate_pass,
    // aggregate_positive, aggregate_ts, and crlf. Policy fail/ignore pairs
    // match across effort, as do ambiguous and invalid advise pairs, also in
    // TypeScript. `verdict_inputs_advise` rules match; low also
    // reports unresolved advisories on lines 5 and 6. SqlVerdictStatus stays
    // in the unit test. Advise keeps `rules` empty. Ignore is empty rules and
    // empty advisories.
    let rows = [
        include!("cli_postgres_snapshot_transformed_uuid_predicates/view_and_argument_cases.rs")
            .as_slice(),
        include!("cli_postgres_snapshot_transformed_uuid_predicates/predicate_cases.rs").as_slice(),
    ];
    let root = rules_path(rule, "fixture", ".");
    let cases: Vec<_> = rows
        .into_iter()
        .flatten()
        .map(|&(label, config)| (label, root.clone(), rules_path(rule, "configs", config)))
        .collect();
    assert_saved_fixture("postgres_no_transformed_uuid_predicates", &cases);
}

#[test]
fn postgres_anchored_transformed_uuid_predicates_check_json_snapshot() {
    let rule = "postgres-no-transformed-uuid-predicates";
    let root = rules_path(rule, "fixture", ".");
    for shape in [
        "residual",
        "left-join",
        "range",
        "indexes",
        "embedded",
        "volatile",
        "operators",
    ] {
        let cases = ["", "-low"].map(|effort| {
            (
                if effort.is_empty() { "max" } else { "low" },
                root.clone(),
                rules_path(rule, "configs", &format!("anchored-{shape}{effort}.yml")),
            )
        });
        assert_saved_fixture(
            &format!("postgres_uuid_anchored_{}", shape.replace('-', "_")),
            &cases,
        );
    }
    assert_saved_fixture(
        "postgres_uuid_anchored_off",
        &[("off", root, rules_path(rule, "configs", "anchored-off.yml"))],
    );
}

/// Each rule says "could not be parsed" only for SQL that was read in full. SQL that was
/// read in part, or not at all, keeps the advice to pass SQL that can be read.
#[test]
fn postgres_unparsed_and_partly_read_sql_check_json_snapshot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/unparsed-and-partly-read-sql");
    let cases =
        ["max", "low"].map(|effort| (effort, root.clone(), root.join(format!("{effort}.yml"))));
    assert_saved_fixture("postgres_unparsed_and_partly_read_sql", &cases);
}
