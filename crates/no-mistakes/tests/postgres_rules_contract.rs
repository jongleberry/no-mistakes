use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn configured_rules_dispatch_saved_migrations_to_their_evaluators() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (rule, fixture, file, target) in [
        (
            "postgres-constraint-validate",
            "fail-missing",
            "migrations/001.sql",
            "comments.comments_body_check",
        ),
        (
            "postgres-require-named-constraints",
            "fail-fk",
            "migrations/001.sql",
            "children.FOREIGN KEY",
        ),
        (
            "postgres-require-fk-on-delete",
            "fail",
            "migrations/001.sql",
            "children.parent_id",
        ),
        (
            "postgres-identifier-length",
            "fail",
            "migrations/long.sql",
            "idx_invoice_line_items_account_id_created_at_status_currency_code",
        ),
        (
            "postgres-no-add-column",
            "fail",
            "migrations/001.sql",
            "posts.status",
        ),
        (
            "postgres-fk-index",
            "fail",
            "migrations/001.sql",
            "comments.post_id",
        ),
        (
            "postgres-redundant-index",
            "fail",
            "migrations/001.sql",
            "events.idx_events__topic_id",
        ),
    ] {
        let root = rules.join(rule).join("fixture").join(fixture);
        let findings = run_filesystem_rules(&root, None).unwrap();
        assert!(
            findings.iter().any(|finding| finding.rule == rule
                && finding.target.as_deref() == Some(target)
                && finding.file == file),
            "{rule}: {findings:?}"
        );
    }
}

#[test]
fn prepared_bounds_dispatch_preserves_statement_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-bounded-statements/issue-3445/fixture");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let locations: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-bounded-statements")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        locations,
        [2, 4, 6, 8].map(|line| ("statements.sql", line, Some("table:custom")))
    );
}

#[test]
fn prepared_column_naming_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-naming/fixture");
    let findings = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-column-naming"
                && finding.target.as_deref() == Some("column:accounts.active")
        }),
        "{findings:?}"
    );

    let findings = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-column-naming"
                && finding
                    .message
                    .contains("stale postgres-column-naming allow entry")
        }),
        "{findings:?}"
    );
}

#[test]
fn prepared_object_naming_dispatch_preserves_findings_and_plural_ignore_audit() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-object-naming/fixture");
    let findings = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-object-naming"
                && finding.target.as_deref() == Some("table:invoice_line")
        }),
        "{findings:?}"
    );

    let findings = run_filesystem_rules(&fixtures.join("ignore-patterns-stale"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "unused-allow-entry"
                && finding.message.contains("plural.ignorePatterns")
        }),
        "{findings:?}"
    );
}

#[test]
fn prepared_grouping_dispatch_preserves_select_sites() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-grouping-not-aggregation/fixture/shared-walk");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let mut sites: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-grouping-not-aggregation")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("queries.sql", 1, Some("aggregate-existence-test")),
            ("queries.sql", 4, Some("distinct-join-filter")),
            ("queries.sql", 8, Some("distinct-over-unique-key")),
        ]
    );
}

#[test]
fn prepared_duplicate_function_body_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-duplicate-function-body/fixture");
    let findings = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    let targets: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-duplicate-function-body")
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        [
            "function:fn_reject_invoices_update",
            "function:fn_reject_orders_update",
            "function:fn_reject_refunds_update",
        ]
    );

    let findings = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-duplicate-function-body"
                && finding.target.as_deref() == Some("function:fn_orders_audit")
                && finding.message.contains(
                    "stale postgres-duplicate-function-body allow entry: function:fn_orders_audit",
                )
        }),
        "{findings:?}"
    );
}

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
        "crates/no-mistakes-postgres-rules/src/column_naming/scan.rs",
        "crates/no-mistakes-postgres-rules/src/duplicate_function_body/scan.rs",
        "crates/no-mistakes-postgres-rules/src/explicit_columns/fragment_ast.rs",
        "crates/no-mistakes-postgres-rules/src/finite_text_columns/scan.rs",
        "crates/no-mistakes-postgres-rules/src/grouping_not_aggregation/existence.rs",
        "crates/no-mistakes-postgres-rules/src/key_column_types/scan.rs",
        "crates/no-mistakes-postgres-rules/src/object_naming/pattern.rs",
        "crates/no-mistakes-postgres-rules/src/redundant_index/scan.rs",
        "crates/no-mistakes-postgres-rules/src/redundant_index/catalog.rs",
        "crates/no-mistakes-postgres-rules/src/relational_storage/scan.rs",
        "crates/no-mistakes-postgres-rules/src/table_shape/check.rs",
        "test-cases/rules/postgres-array-columns/fixture/fail/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/fail/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/fail-stale-allow/schema.json",
        "test-cases/rules/postgres-duplicate-function-body/fixture/fail/schema.json",
        "test-cases/rules/postgres-relational-storage/configs/stale.yml",
        "test-cases/rules/postgres-relational-storage/fixture/stale/schema.json",
        "test-cases/rules/postgres-redundant-index/fixture/catalog-view-locations/schema.json",
        "test-cases/rules/postgres-finite-text-columns/fixture/fail/schema.json",
        "test-cases/rules/postgres-fk-index/fixture/fail/migrations/001.sql",
        "test-cases/rules/postgres-no-add-column/fixture/fail/migrations/001.sql",
        "test-cases/rules/postgres-identifier-length/fixture/fail/migrations/long.sql",
        "test-cases/rules/postgres-key-column-types/fixture/fail/schema.json",
        "test-cases/rules/postgres-redundant-index/fixture/fail/migrations/001.sql",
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
        "test-cases/rules/postgres-duplicate-function-body/fixture/pass/schema.json",
        "test-cases/rules/postgres-fk-index/fixture/pass/migrations/001.sql",
        "test-cases/rules/postgres-table-shape/fixture/pass/schema.json",
        "test-cases/rules/postgres-column-naming/fixture/pass/schema.json",
        "test-cases/rules/postgres-key-column-types/fixture/pass/schema.json",
        "test-cases/rules/postgres-array-columns/fixture/pass/schema.json",
        "test-cases/rules/postgres-object-naming/fixture/ignore-patterns-overlap/schema.json",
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
    assert_eq!(
        cargo_checks("crates/no-mistakes/src/codebase/rules/postgres_key_column_types.rs"),
        vec![
            "rust-architecture-validation",
            "rust-postgres-rules-contract",
        ]
    );
    for file in [
        "fixtures/postgres/object-naming/external-enum-scope/baseline.json",
        "fixtures/postgres/finite-text/review-followups/schema.json",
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
        "test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments/dotted-alias.sql",
        "test-cases/rules/postgres-bounded-statements/issue-3114-exact/fixture/r3-domain-basic.sql",
        "test-cases/rules/postgres-bounded-statements/issue-3151/fixture/schema.json",
        "test-cases/rules/postgres-bounded-statements/domain-rows-precedence/sql/lookups.sql",
        "test-cases/rules/postgres-bounded-statements/fixture/column-policy/sql/column-bounds.sql",
        "test-cases/rules/postgres-bounded-statements/fixture/view-key-evidence/open.sql",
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

#[test]
fn prepared_finite_text_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-finite-text-columns/fixture");
    let findings = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-finite-text-columns"
                && finding.target.as_deref() == Some("column:invoices.status")
        }),
        "{findings:?}"
    );

    let findings = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-finite-text-columns"
                && finding.target.as_deref() == Some("column:accounts.missing")
                && finding
                    .message
                    .contains("stale postgres-finite-text-columns allow entry")
        }),
        "{findings:?}"
    );
}

#[test]
fn prepared_relational_storage_dispatch_preserves_findings_and_ordering_error() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-relational-storage");
    let fail = run_filesystem_rules(&base.join("fixture/fail"), None).unwrap();
    assert_eq!(
        fail.iter()
            .filter(|finding| finding.rule == "postgres-relational-storage")
            .count(),
        7
    );
    let stale = run_filesystem_rules(
        &base.join("fixture/stale"),
        Some(&base.join("configs/stale.yml")),
    )
    .unwrap();
    assert!(stale.iter().any(|finding| finding
        .message
        .contains("stale postgres-relational-storage")));
    let mismatch = run_filesystem_rules(
        &base.join("fixture/mismatch"),
        Some(&base.join("configs/mismatch.yml")),
    )
    .unwrap();
    assert!(mismatch.iter().any(|finding| {
        finding
            .message
            .contains("is not a generated foreign-key or self-root alias")
    }));
    let ordering = run_filesystem_rules(
        &base.join("fixture/ordering"),
        Some(&base.join("configs/catalog.yml")),
    )
    .unwrap_err()
    .to_string();
    assert!(ordering.contains("ordering-only coverage"), "{ordering}");
}

#[test]
fn prepared_key_column_types_dispatch_preserves_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-key-column-types/fixture/fail");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let targets: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-key-column-types")
        .map(|finding| (finding.file.as_str(), finding.target.as_deref()))
        .collect();
    assert_eq!(
        targets,
        [
            (
                "schema.json",
                Some("constraint:composite_orders.composite_orders_pkey")
            ),
            (
                "schema.json",
                Some("constraint:legacy_order.legacy_order_fkey")
            ),
            (
                "schema.json",
                Some("constraint:partitioned_parent.partitioned_parent_pkey")
            ),
            (
                "schema.json",
                Some("constraint:partitioned_subparent.partitioned_subparent_pkey")
            ),
        ]
    );
}

#[test]
fn explicit_columns_dispatches_prepared_embedded_stars() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/embedded");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let locations: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-explicit-columns")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(locations, [("src/query.ts", 4, Some("orders"))]);
}

#[test]
fn prepared_table_shape_dispatch_preserves_findings_and_usage() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture");
    let fail = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-table-shape"
                && finding.target.as_deref() == Some("table:order_history")
        }),
        "{fail:?}"
    );
    let usage = run_filesystem_rules(&fixtures.join("catalog-usage"), None).unwrap();
    assert!(
        usage.iter().any(|finding| {
            finding.rule == "postgres-table-shape"
                && finding.target.as_deref() == Some("column:jobs.legacy_name")
        }),
        "{usage:?}"
    );
}

#[test]
fn prepared_array_columns_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-array-columns/fixture");
    let fail = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-array-columns"
                && finding.target.as_deref() == Some("column:orders.tag_names")
        }),
        "{fail:?}"
    );
    let stale = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-array-columns"
                && finding.target.as_deref() == Some("column:accounts.missing")
                && finding
                    .message
                    .contains("stale postgres-array-columns allow entry")
        }),
        "{stale:?}"
    );
}
