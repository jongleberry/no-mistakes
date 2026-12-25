//! Cli postgres integration tests, linked in one harness.

include!("cli_postgres_part1.rs");

#[test]
fn projected_view_types_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/view-bindings");
    check_json_snapshot::assert_saved_fixture(
        "projected_view_types",
        &["bindings", "skip", "temporal"]
            .map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
    );
}

include!("cli_postgres_part2.rs");

#[path = "cli_check_postgres_supplement.rs"]
mod cli_check_postgres_supplement;
#[path = "cli_check_postgres_supplement_drops.rs"]
mod cli_check_postgres_supplement_drops;
#[path = "cli_check_postgres_supplement_exprs.rs"]
mod cli_check_postgres_supplement_exprs;
#[path = "cli_check_postgres_supplement_fallbacks.rs"]
mod cli_check_postgres_supplement_fallbacks;
#[path = "cli_check_postgres_supplement_indexes.rs"]
mod cli_check_postgres_supplement_indexes;
#[path = "cli_check_postgres_supplement_objects.rs"]
mod cli_check_postgres_supplement_objects;
#[path = "cli_check_postgres_supplement_scoping.rs"]
mod cli_check_postgres_supplement_scoping;
#[path = "cli_check_postgres_supplement_skip_pk.rs"]
mod cli_check_postgres_supplement_skip_pk;
#[path = "cli_check_postgres_supplement_static_pk.rs"]
mod cli_check_postgres_supplement_static_pk;
#[path = "cli_check_postgres_supplement_trigger_fn.rs"]
mod cli_check_postgres_supplement_trigger_fn;
#[path = "cli_check_postgres_supplement_views.rs"]
mod cli_check_postgres_supplement_views;

#[path = "cli_postgres_snapshot_identifier_issues.rs"]
mod cli_postgres_snapshot_identifier_issues;

#[path = "cli_postgres_snapshot_issue_3505.rs"]
mod cli_postgres_snapshot_issue_3505;

#[path = "cli_postgres_snapshot_redundant_index_same_file.rs"]
mod cli_postgres_snapshot_redundant_index_same_file;

#[path = "cli_postgres_snapshot_redundant_index_names.rs"]
mod cli_postgres_snapshot_redundant_index_names;

#[path = "cli_postgres_snapshot_shared_columns.rs"]
mod cli_postgres_snapshot_shared_columns;

#[path = "cli_postgres_snapshot_redundant_index_session.rs"]
mod cli_postgres_snapshot_redundant_index_session;

#[path = "cli_postgres_snapshot_grouping_unanalyzable.rs"]
mod cli_postgres_snapshot_grouping_unanalyzable;

#[path = "cli_postgres_snapshot_lock_written_rows_catalog.rs"]
mod cli_postgres_snapshot_lock_written_rows_catalog;

#[path = "cli_postgres_snapshot_frozen_followups.rs"]
mod cli_postgres_snapshot_frozen_followups;
#[path = "cli_postgres_snapshot_lock_written_rows_followup.rs"]
mod cli_postgres_snapshot_lock_written_rows_followup;
#[path = "cli_postgres_snapshot_plain_helper_location.rs"]
mod cli_postgres_snapshot_plain_helper_location;
#[path = "cli_postgres_snapshot_transported_executors.rs"]
mod cli_postgres_snapshot_transported_executors;

#[path = "cli_postgres_snapshot_spread_executor_escape.rs"]
mod cli_postgres_snapshot_spread_executor_escape;
#[path = "cli_postgres_snapshot_unresolved_inputs_full_list.rs"]
mod cli_postgres_snapshot_unresolved_inputs_full_list;

#[path = "cli_postgres_snapshot_indexed_identifier.rs"]
mod cli_postgres_snapshot_indexed_identifier;

#[path = "cli_postgres_snapshot_issue_3651.rs"]
mod cli_postgres_snapshot_issue_3651;

#[path = "cli_postgres_snapshot_require_query_annotation_destructured.rs"]
mod cli_postgres_snapshot_require_query_annotation_destructured;

#[path = "cli_postgres_snapshot_callable_transaction.rs"]
mod cli_postgres_snapshot_callable_transaction;

#[path = "cli_postgres_snapshot_lock_written_rows_patterns.rs"]
mod cli_postgres_snapshot_lock_written_rows_patterns;

#[path = "cli_postgres_snapshot_closed_sql_expansion.rs"]
mod cli_postgres_snapshot_closed_sql_expansion;

#[path = "cli_postgres_snapshot_skipped_forms.rs"]
mod cli_postgres_snapshot_skipped_forms;

#[path = "cli_postgres_snapshot_lock_opened.rs"]
mod cli_postgres_snapshot_lock_opened;

#[path = "cli_postgres_snapshot_sql_closed_values.rs"]
mod cli_postgres_snapshot_sql_closed_values;

#[path = "cli_postgres_snapshot_sql_const_catalogs.rs"]
mod cli_postgres_snapshot_sql_const_catalogs;

#[path = "cli_postgres_snapshot_sql_imported_constants.rs"]
mod cli_postgres_snapshot_sql_imported_constants;

#[path = "cli_postgres_csharp_swift.rs"]
mod cli_postgres_csharp_swift;
#[path = "cli_postgres_lock_inventory.rs"]
mod cli_postgres_lock_inventory;
#[path = "cli_postgres_lock_inventory_lifecycle.rs"]
mod cli_postgres_lock_inventory_lifecycle;
#[path = "cli_postgres_lock_inventory_rust_sqlx.rs"]
mod cli_postgres_lock_inventory_rust_sqlx;
#[path = "cli_postgres_lock_reason.rs"]
mod cli_postgres_lock_reason;
#[path = "cli_postgres_lock_reason_followed.rs"]
mod cli_postgres_lock_reason_followed;
#[path = "cli_postgres_lock_reason_ordering_rust_sqlx.rs"]
mod cli_postgres_lock_reason_ordering_rust_sqlx;
#[path = "cli_postgres_lock_reason_statement_above.rs"]
mod cli_postgres_lock_reason_statement_above;
#[path = "cli_postgres_python_psycopg.rs"]
mod cli_postgres_python_psycopg;

#[path = "cli_postgres_snapshot_catalog_counts.rs"]
mod cli_postgres_snapshot_catalog_counts;
#[path = "cli_postgres_snapshot_column_bound_evidence.rs"]
mod cli_postgres_snapshot_column_bound_evidence;

#[path = "cli_postgres_rust_sqlx.rs"]
mod cli_postgres_rust_sqlx;
#[path = "cli_postgres_rust_sqlx_comments.rs"]
mod cli_postgres_rust_sqlx_comments;
#[path = "cli_postgres_rust_sqlx_unbounded.rs"]
mod cli_postgres_rust_sqlx_unbounded;

#[path = "cli_postgres_rust_rule_isolation.rs"]
mod cli_postgres_rust_rule_isolation;
#[path = "cli_postgres_snapshot_nested_selection.rs"]
mod cli_postgres_snapshot_nested_selection;

#[path = "cli_postgres_snapshot_generated_column_writes_legacy.rs"]
mod cli_postgres_snapshot_generated_column_writes_legacy;

#[path = "cli_postgres_held_client_bun_redis.rs"]
mod cli_postgres_held_client_bun_redis;
#[path = "cli_postgres_held_client_imported_calls.rs"]
mod cli_postgres_held_client_imported_calls;
#[path = "cli_postgres_held_client_native.rs"]
mod cli_postgres_held_client_native;

#[path = "cli_postgres_snapshot_sql_statement_policy_manifest.rs"]
mod cli_postgres_snapshot_sql_statement_policy_manifest;

#[path = "cli_postgres_snapshot_sql_statement_policy_manifest_projects.rs"]
mod cli_postgres_snapshot_sql_statement_policy_manifest_projects;

#[path = "cli_postgres_snapshot_sql_statement_policy_manifest_objects.rs"]
mod cli_postgres_snapshot_sql_statement_policy_manifest_objects;

#[path = "cli_postgres_snapshot_inheritance_siblings.rs"]
mod cli_postgres_snapshot_inheritance_siblings;

#[path = "cli_postgres_snapshot_domain_cast_cascade.rs"]
mod cli_postgres_snapshot_domain_cast_cascade;
#[path = "cli_postgres_snapshot_domain_identity.rs"]
mod cli_postgres_snapshot_domain_identity;
#[path = "cli_postgres_snapshot_explicit_columns/row_wildcards.rs"]
mod cli_postgres_snapshot_explicit_columns_row_wildcards;
#[path = "cli_postgres_snapshot_idempotent_insert_unread_ddl.rs"]
mod cli_postgres_snapshot_idempotent_insert_unread_ddl;
#[path = "cli_postgres_snapshot_migration_order.rs"]
mod cli_postgres_snapshot_migration_order;

#[test]
fn generated_schema_move_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-generated-replay/move");
    check_json_snapshot::assert_saved_fixture(
        "generated_schema_move",
        &[
            "writes",
            "moved",
            "ignore",
            "review",
            "unresolved",
            "shadow",
            "lifetimes",
            "transient",
            "dropped",
        ]
        .map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
    );
}

#[test]
fn derived_sets_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/derived-sets");
    check_json_snapshot::assert_saved_fixture(
        "derived_sets",
        &[
            ("members", root.clone(), root.join(".no-mistakes.yml")),
            ("shared", root.clone(), root.join("shared.yml")),
            ("roots", root.clone(), root.join("roots.yml")),
        ],
    );
}

#[test]
fn derived_naming_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/derived-naming");
    check_json_snapshot::assert_saved_fixture(
        "derived_naming",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn identifier_expansion_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/identifier-expansion");
    check_json_snapshot::assert_saved_fixture(
        "identifier_expansion",
        &[
            ("paired", root.clone(), root.join(".no-mistakes.yml")),
            ("members", root.clone(), root.join("shapes.yml")),
            ("refine", root.clone(), root.join("refine.yml")),
        ],
    );
}

#[test]
fn equality_guards_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/equality-guards");
    check_json_snapshot::assert_saved_fixture(
        "equality_guards",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn narrowing_exits_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/narrowing-exits");
    check_json_snapshot::assert_saved_fixture(
        "narrowing_exits",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn narrowing_runtime_union_check_json_snapshot() {
    let root = check_json_snapshot::rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "runtime-union",
    );
    check_json_snapshot::assert_saved_fixture(
        "narrowing_runtime_union",
        &[("guards", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn exported_paired_find_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/exported-paired-find");
    let demo = root.with_file_name("exported-paired-find-demo");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "exported_paired_find",
        &[
            ("demo", demo.clone(), demo.join(".no-mistakes.yml")),
            ("importers", root.clone(), root.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn imported_element_type_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/imported-element-type");
    let demo = root.with_file_name("imported-element-type-demo");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "imported_element_type",
        &[
            ("demo", demo.clone(), demo.join(".no-mistakes.yml")),
            ("imports", root.clone(), root.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn imported_element_type_followups_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/imported-element-type-followups");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "imported_element_type_followups",
        &[
            ("unscoped", root.clone(), root.join("unscoped.yml")),
            (
                "unscoped_no_offset",
                root.clone(),
                root.join("unscoped-no-offset.yml"),
            ),
            (
                "scoped_no_offset",
                root.clone(),
                root.join("scoped-no-offset.yml"),
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let scoped = &reports["scoped_no_offset"]["report"];
    let unscoped = &reports["unscoped_no_offset"]["report"];
    assert_eq!(scoped["rules"], unscoped["rules"]);
    assert_eq!(scoped["sqlVerdicts"], unscoped["sqlVerdicts"]);
}

#[test]
fn postgres_lock_reason_order_check_json_snapshot() {
    use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
    let root = check_json_snapshot::rules_path("postgres-lock-reason", "fixture", "order");
    let cases = [("order", root.clone(), root.join(".no-mistakes.yml"))];
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_lock_reason_order",
        &cases,
        &[],
        &[],
    );
    let findings = reports["order"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{reports:?}");
    assert_eq!(findings[0]["line"], 4);
    assert_eq!(findings[1]["line"], 6);
    let report = run(&PostgresLockInventoryOptions {
        config: Some(root.join("inventory.yml")),
        root,
        write_baseline: false,
    })
    .unwrap();
    assert_eq!(report.reason_counts["order"], 3);
    assert_eq!(report.reason_counts["ux"], 1);
    assert_eq!(report.sites[0].other.as_deref(), Some("fn_project"));
    assert_eq!(report.sites[1].other, None);
    assert_eq!(report.sites[2].other, None);
    assert_eq!(report.counts["for-update"], 4);
}

#[test]
fn postgres_lock_reason_category_trim_check_json_snapshot() {
    use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
    let root = check_json_snapshot::rules_path("postgres-lock-reason", "fixture", "category-trim");
    let cases = [("category-trim", root.clone(), root.join(".no-mistakes.yml"))];
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_lock_reason_category_trim",
        &cases,
        &[],
        &[],
    );
    let findings = reports["category-trim"]["report"]["rules"]
        .as_array()
        .unwrap();
    let advisories = reports["category-trim"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 5, "{reports:?}");
    let finding_locs: Vec<_> = findings
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap(),
                entry["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        finding_locs,
        vec![
            ("pipe-separator.sql", 4),
            ("surrounding-punctuation.sql", 2),
            ("surrounding-punctuation.sql", 4),
            ("surrounding-punctuation.sql", 6),
            ("trailing-period.sql", 2),
        ]
    );
    assert_eq!(advisories.len(), 2, "{reports:?}");
    let advisory_locs: Vec<_> = advisories
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap(),
                entry["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        advisory_locs,
        vec![("pipe-separator.sql", 6), ("trailing-period.sql", 4)]
    );
    assert!(findings
        .iter()
        .chain(advisories.iter())
        .all(|entry| entry["file"] != "counter-rejected.sql"));

    let report = run(&PostgresLockInventoryOptions {
        config: Some(root.join("inventory.yml")),
        root,
        write_baseline: false,
    })
    .unwrap();
    assert_eq!(report.counts["for-update"], 13);
    assert_eq!(report.reason_counts["order"], 6);
    assert_eq!(report.reason_counts["ux"], 2);
    let piped = report
        .sites
        .iter()
        .find(|site| site.file == "pipe-separator.sql" && site.line == 2)
        .unwrap();
    assert_eq!(piped.reason_category.as_deref(), Some("order"));
    assert_eq!(piped.other.as_deref(), Some("fn_project"));
    let counter_sites: Vec<_> = report
        .sites
        .iter()
        .filter(|site| site.file == "counter-rejected.sql")
        .collect();
    assert_eq!(counter_sites.len(), 5);
    assert!(counter_sites
        .iter()
        .all(|site| site.reason_category.is_none() && site.other.is_none()));
}

#[test]
fn caller_alias_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn caller_alias_offset_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias-offset");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias_offset",
        &[
            ("ignore", root.clone(), root.join("ignore.yml")),
            ("advise", root.clone(), root.join("advise.yml")),
        ],
    );
}

#[test]
fn caller_alias_offset_latin1_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias-offset-latin1");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias_offset_latin1",
        &[("advise", root.clone(), root.join("advise.yml"))],
    );
}

#[test]
fn partial_locks_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/partial-locks");
    check_json_snapshot::assert_saved_fixture(
        "partial_locks",
        &[("partial", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn conditional_export_trust_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conditional-export-trust");
    let control = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conditional-export-trust-control");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "conditional_export_trust",
        &[
            ("conditional", root.clone(), root.join(".no-mistakes.yml")),
            ("control", control.clone(), control.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let files = |label: &str| {
        reports[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .map(|finding| finding["file"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert!(files("conditional").contains(&"kit/bun.mts"), "{reports}");
    assert!(
        !files("conditional").contains(&"kit/standard.mts"),
        "{reports}"
    );
    assert!(files("control").contains(&"kit/standard.mts"), "{reports}");
    assert!(!files("control").contains(&"kit/bun.mts"), "{reports}");
}
