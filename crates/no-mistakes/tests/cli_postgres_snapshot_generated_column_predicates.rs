use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_generated_column_predicates_external_extra_search_path_snapshot() {
    let root = rules_path(
        "postgres-generated-column-predicates",
        "fixture",
        "external-extra-search-path",
    );
    assert_saved_fixture(
        "postgres_generated_column_predicates_external_extra_search_path",
        &[(
            "external_extra",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn postgres_generated_column_predicates_plain_temporary_table_snapshot() {
    let root = rules_path(
        "postgres-generated-column-predicates",
        "fixture",
        "plain-temporary-table",
    );
    assert_saved_fixture(
        "postgres_generated_column_predicates_plain_temporary_table",
        &[(
            "plain_temporary_table",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn postgres_generated_column_predicates_check_json_snapshot() {
    let rule = "postgres-generated-column-predicates";
    // check_with_files outputs from tests.rs, followup_tests.rs, and
    // history_tests.rs. Directive fixtures are the suppressed CLI outcome.
    let cases = [
        ("final_drop", "final-drop", "sql.yml"),
        ("final_rename", "final-rename", "sql.yml"),
        ("scratch_rollback", "scratch-rollback", "sql.yml"),
        ("rollback_overlay", "rollback-overlay", "sql.yml"),
        ("rollback_add", "rollback-add", "sql.yml"),
        ("rollback_temp", "rollback-temp", "sql.yml"),
        ("rollback_move_rename", "rollback-move-rename", "sql.yml"),
        ("invalid_examples", "reported", "sql.yml"),
        ("standalone_table", "standalone", "sql.yml"),
        ("valid_examples", "pass", "sql.yml"),
        // Messages must not contain note_at or ambiguous.
        ("stored_and_virtual", "edges", "sql.yml"),
        ("non_primary_key_argument", "edges", "pk-off.yml"),
        // Messages must not contain ORDER BY.
        ("where_clause_only", "reported", "where-only.yml"),
        // Messages must not contain WHERE filters.
        ("order_clause_only", "reported", "order-only.yml"),
        // Messages must not contain WHERE filters.
        ("join_clause_only", "edges", "join-only.yml"),
        ("stale_extra_column", "reported", "stale.yml"),
        (
            "extra_column_absent_from_schema",
            "extra-invoices",
            "extra-invoices.yml",
        ),
        // Messages must not contain ORDER BY.
        ("include_skips_order", "include-order", "include-order.yml"),
        ("no_tracked_columns", "coverage", "coverage.yml"),
        ("suppressed_predicates", "suppress", "sql.yml"),
        ("unsuppressed_predicates", "suppress-raw", "sql.yml"),
        // Messages must not contain UUIDv7 bound or primary-key index.
        ("lines", "loc-lines", "sql.yml"),
        ("inequality", "loc-inequality", "sql.yml"),
        ("alias", "loc-alias", "sql.yml"),
        ("mutations", "loc-mutations", "sql.yml"),
        ("alter", "loc-alter", "sql.yml"),
        ("qualified", "loc-qualified", "sql.yml"),
        ("join_scope", "loc-join-scope", "sql.yml"),
        ("unknown_relation", "loc-unknown", "sql.yml"),
        ("ext_ts", "ext-ts", "sql.yml"),
        ("ext_ts_include", "ext-ts", "ext-ts.yml"),
        ("ext_mjs", "ext-mjs", "sql.yml"),
        ("ext_mjs_include", "ext-mjs", "ext-mjs.yml"),
        ("ext_cjs", "ext-cjs", "sql.yml"),
        ("ext_cjs_include", "ext-cjs", "ext-cjs.yml"),
        ("ext_jsx", "ext-jsx", "sql.yml"),
        ("ext_jsx_include", "ext-jsx", "ext-jsx.yml"),
        ("ext_cts", "ext-cts", "sql.yml"),
        ("ext_cts_include", "ext-cts", "ext-cts.yml"),
        // Messages must not contain JOIN ON compares.
        (
            "clauses_without_join",
            "clause-join-inputs",
            "where-order.yml",
        ),
        // Messages must not contain uuid_extract_timestamp(id).
        (
            "extra_column_without_schema",
            "extra-events",
            "extra-events.yml",
        ),
        (
            "copied_generated_columns",
            "copied-generated",
            "copied-generated.yml",
        ),
        ("parse_error_line", "parse-error", "sql.yml"),
        ("review_suppress_sql", "review-suppress-sql-raw", "sql.yml"),
        (
            "review_suppress_sql_hidden",
            "review-suppress-sql",
            "sql.yml",
        ),
        ("review_suppress_ts", "review-suppress-ts-raw", "sql.yml"),
        ("review_suppress_ts_hidden", "review-suppress-ts", "sql.yml"),
        // Messages must not contain UUIDv7, same order, or primary-key index.
        (
            "arbitrary_generation_function",
            "custom-fn",
            "custom-fn.yml",
        ),
        ("quoted_names", "quoted-names", "sql.yml"),
        ("dynamic_call", "dynamic-owner", "sql.yml"),
        ("history_alter", "history-alter", "sql.yml"),
        ("history_drop", "history-drop", "sql.yml"),
        ("history_recreate", "history-recreate", "sql.yml"),
        ("history_same_file", "history-same-file", "sql.yml"),
        (
            "creation_namespace",
            "creation-namespace",
            "creation-namespace.yml",
        ),
        ("prepared_reuse", "prepared-reuse", "prepared-reuse.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    let mut cases = cases.to_vec();
    // The stale entry is anchored on the config file. That file has to live
    // inside the check root so its path normalizes the same way on every OS.
    let stale_root = rules_path(rule, "fixture", "stale-extra");
    let stale = cases
        .iter_mut()
        .find(|(label, _, _)| *label == "stale_extra_column")
        .expect("stale extra column case");
    stale.1 = stale_root.clone();
    stale.2 = stale_root.join("stale.yml");
    assert_saved_fixture("postgres_generated_column_predicates", &cases);
}

#[test]
fn generated_column_file_boundaries_check_json_snapshot() {
    let root = rules_path(
        "postgres-generated-column-predicates",
        "fixture",
        "boundaries",
    );
    assert_saved_fixture(
        "generated_column_file_boundaries",
        &[("boundaries", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn generated_column_application_boundaries_check_json_snapshot() {
    // Permanent DDL starts replay. A read before CREATE cannot borrow the final table.
    let cases = ["temp-report", "retired", "history-prefix"].map(|case| {
        let root = rules_path("postgres-generated-column-predicates", "fixture", case);
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture("generated_column_application_boundaries", &cases);
}

#[test]
fn postgres_catalog_page_and_predicate_snapshot() {
    let page = rules_path("postgres-bounded-statements", "fixture", "physical-page");
    let catalog = rules_path(
        "postgres-generated-column-predicates",
        "fixture",
        "catalog-only",
    );
    assert_saved_fixture(
        "postgres_catalog_page_and_predicate",
        &[
            ("physical_page", page.clone(), page.join(".no-mistakes.yml")),
            (
                "catalog_only",
                catalog.clone(),
                catalog.join(".no-mistakes.yml"),
            ),
            ("fallback", catalog.clone(), catalog.join("fallback.yml")),
            ("catalog_paths", catalog.clone(), catalog.join("paths.yml")),
        ],
    );
}

#[test]
fn postgres_staged_keys_snapshot() {
    let root = rules_path("postgres-bounded-statements", "fixture", "staged-keys");
    assert_saved_fixture(
        "postgres_staged_keys",
        &[("staged_keys", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
