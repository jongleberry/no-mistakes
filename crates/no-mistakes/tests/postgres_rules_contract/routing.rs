use std::path::Path;

#[test]
fn postgres_rules_edits_route_to_crate_and_contract_without_workspace_fallback() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo_checks = |file: &str| {
        let args = no_mistakes::impacted_checks::ImpactedChecksArgs {
            files: vec![file.into()],
            root: repo_root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: true,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        };
        let report = no_mistakes::impacted_checks::generate_impacted_checks(&args).unwrap();
        assert!(!report.fallback_triggered, "{file}");
        let mut names: Vec<String> = report
            .checks
            .into_iter()
            .filter(|check| check.command.first().map(String::as_str) == Some("cargo"))
            .map(|check| check.name)
            .collect();
        names.sort();
        names
    };
    for file in [
        "crates/no-mistakes-postgres-rules/src/array_columns/scan.rs",
        "crates/no-mistakes-postgres-rules/src/bounded_statements/evaluate.rs",
        "crates/no-mistakes-postgres-rules/src/bounded_statements/messages.rs",
        "crates/no-mistakes-postgres-rules/src/bounded_statements/options.rs",
        "crates/no-mistakes-postgres-rules/src/bounded_statements/verdict.rs",
        "crates/no-mistakes-postgres-rules/src/column_check_constraints/proof.rs",
        "crates/no-mistakes-postgres-rules/src/column_naming/scan.rs",
        "crates/no-mistakes-postgres-rules/src/column_requires_trigger/scan.rs",
        "crates/no-mistakes-postgres-rules/src/duplicate_function_body/scan.rs",
        "crates/no-mistakes-postgres-rules/src/explicit_columns/evaluate.rs",
        "crates/no-mistakes-postgres-rules/src/explicit_columns/fragment_ast.rs",
        "crates/no-mistakes-postgres-rules/src/explicit_columns/options.rs",
        "crates/no-mistakes-postgres-rules/src/finite_text_columns/scan.rs",
        "crates/no-mistakes-postgres-rules/src/grouping_not_aggregation/existence.rs",
        "crates/no-mistakes-postgres-rules/src/key_column_types/scan.rs",
        "crates/no-mistakes-postgres-rules/src/materialized_view_shape/scan.rs",
        "crates/no-mistakes-postgres-rules/src/object_naming/pattern.rs",
        "crates/no-mistakes-postgres-rules/src/polymorphic_target/scan.rs",
        "crates/no-mistakes-postgres-rules/src/redundant_index/scan.rs",
        "crates/no-mistakes-postgres-rules/src/redundant_index/catalog.rs",
        "crates/no-mistakes-postgres-rules/src/redundant_index/twins.rs",
        "crates/no-mistakes-postgres-rules/src/relational_storage/scan.rs",
        "crates/no-mistakes-postgres-rules/src/required_comments/scan.rs",
        "crates/no-mistakes-postgres-rules/src/status_with_lifecycle_timestamps/scan.rs",
        "crates/no-mistakes-postgres-rules/src/table_shape/check.rs",
        "test-cases/rules/postgres-array-columns/fixture/fail/schema.json",
        "test-cases/rules/postgres-column-check-constraints/fixture/fail/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/fail/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/fail-stale-allow/schema.json",
        "test-cases/rules/postgres-column-requires-trigger/fixture/fail/schema.json",
        "test-cases/rules/postgres-duplicate-function-body/fixture/fail/schema.json",
        "test-cases/rules/postgres-relational-storage/configs/stale.yml",
        "test-cases/rules/postgres-relational-storage/fixture/stale/schema.json",
        "test-cases/rules/postgres-redundant-index/fixture/catalog-view-locations/schema.json",
        "test-cases/rules/postgres-redundant-index/fixture/narrower-partial-twins/schema.json",
        "test-cases/rules/postgres-finite-text-columns/fixture/fail/schema.json",
        "test-cases/rules/postgres-fk-index/fixture/fail/migrations/001.sql",
        "test-cases/rules/postgres-no-add-column/fixture/fail/migrations/001.sql",
        "test-cases/rules/postgres-identifier-length/fixture/fail/migrations/long.sql",
        "test-cases/rules/postgres-key-column-types/fixture/fail/schema.json",
        "test-cases/rules/postgres-materialized-view-shape/fixture/fail/schema.json",
        "test-cases/rules/postgres-polymorphic-target/fixture/fail/schema.json",
        "test-cases/rules/postgres-redundant-index/fixture/fail/migrations/001.sql",
        "test-cases/rules/postgres-required-comments/fixture/fail/schema.json",
        "test-cases/rules/postgres-status-with-lifecycle-timestamps/fixture/fail/schema.json",
        "test-cases/rules/postgres-table-shape/fixture/fail/schema.json",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec![
                "rust-postgres-rules-contract",
                "rust-postgres-rules-validation",
            ],
            "{file}"
        );
    }
    for file in [
        "test-cases/rules/postgres-column-check-constraints/fixture/pass/schema.json",
        "test-cases/rules/postgres-duplicate-function-body/fixture/pass/schema.json",
        "test-cases/rules/postgres-fk-index/fixture/pass/migrations/001.sql",
        "test-cases/rules/postgres-required-comments/fixture/pass/schema.json",
        "test-cases/rules/postgres-status-with-lifecycle-timestamps/fixture/pass/schema.json",
        "test-cases/rules/postgres-table-shape/fixture/pass/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/pass/schema.json",
        "test-cases/rules/postgres-column-requires-trigger/fixture/pass/schema.json",
        "test-cases/rules/postgres-key-column-types/fixture/pass/schema.json",
        "test-cases/rules/postgres-materialized-view-shape/fixture/pass/schema.json",
        "test-cases/rules/postgres-polymorphic-target/fixture/pass/schema.json",
        "test-cases/rules/postgres-array-columns/fixture/pass/schema.json",
        "test-cases/rules/postgres-object-naming/fixture/ignore-patterns-overlap/schema.sql",
        "test-cases/rules/postgres-finite-text-columns/fixture/pass/schema.json",
        "test-cases/rules/postgres-relational-storage/fixture/enums/schema.json",
        "test-cases/rules/postgres-relational-storage/configs/bad-reason.yml",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec!["rust-postgres-rules-validation"],
            "{file}"
        );
    }
    assert_eq!(
        cargo_checks(
            "test-cases/rules/postgres-duplicate-function-body/fixture/fail-stale-allow/schema.json"
        ),
        vec!["rust-postgres-rules-contract"]
    );
    for file in [
        "crates/no-mistakes/src/codebase/rules/postgres_bounded_statements.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_column_check_constraints.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_column_requires_trigger.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_explicit_columns.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_key_column_types.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_materialized_view_shape.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_polymorphic_target.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_redundant_index.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_required_comments.rs",
        "crates/no-mistakes/src/codebase/rules/postgres_status_with_lifecycle_timestamps.rs",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec![
                "rust-architecture-validation",
                "rust-postgres-rules-contract",
            ],
            "{file}"
        );
    }
    for file in [
        "fixtures/postgres/object-naming/external-enum-scope/baseline.json",
        "fixtures/postgres/column-requires-trigger/schema.json",
        "fixtures/postgres/finite-text/review-followups/schema.json",
        "fixtures/postgres/required-comments/schema.json",
        "fixtures/postgres/status-lifecycle/schema.json",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec![
                "rust-postgres-rules-validation",
                "rust-postgres-sql-contract",
                "rust-postgres-sql-validation",
            ],
            "{file}"
        );
    }
    for file in [
        "test-cases/rules/postgres-explicit-columns/fixture/edges/sql/builtin-width.sql",
        "test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments/dotted-alias.sql",
        "test-cases/rules/postgres-explicit-columns/fixture/system-width/queries.mts",
        "test-cases/rules/postgres-bounded-statements/issue-3114-exact/fixture/r3-domain-basic.sql",
        "test-cases/rules/postgres-bounded-statements/issue-3151/fixture/schema.json",
        "test-cases/rules/postgres-bounded-statements/domain-rows-precedence/sql/lookups.sql",
        "test-cases/rules/postgres-bounded-statements/fixture/column-policy/sql/column-bounds.sql",
        "test-cases/rules/postgres-bounded-statements/fixture/referential-actions.json",
        "test-cases/rules/postgres-bounded-statements/fixture/schema-2961-remainder.json",
        "test-cases/rules/postgres-bounded-statements/fixture/schema-partition-search-path-evidence.json",
        "test-cases/rules/postgres-bounded-statements/fixture/sql/boolean-keys.sql",
        "test-cases/rules/postgres-bounded-statements/fixture/trigger-direct-scope.json",
        "test-cases/rules/postgres-bounded-statements/fixture/view-key-evidence/open.sql",
        "test-cases/rules/postgres-bounded-statements/materialized-bodies/probes/pools.sql",
        "test-cases/rules/postgres-bounded-statements/materialized-bodies/probes/schema.json",
        "fixtures/postgres/identifier-length/max-bytes.sql",
        "fixtures/postgres/key-column-types/catalogs/missing-primary-index.json",
    ] {
        assert!(
            cargo_checks(file)
                .iter()
                .any(|name| name == "rust-postgres-rules-validation"),
            "{file}"
        );
    }
}
