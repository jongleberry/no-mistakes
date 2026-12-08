use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[path = "postgres_rules_contract/column_requires_trigger.rs"]
mod column_requires_trigger;
#[path = "postgres_rules_contract/redundant_index_twins.rs"]
mod redundant_index_twins;
#[path = "postgres_rules_contract/required_comments.rs"]
mod required_comments;
#[path = "postgres_rules_contract/routing.rs"]
mod routing;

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
fn prepared_column_check_constraints_dispatch_preserves_findings_and_stale_allow() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-check-constraints");
    let fail = run_filesystem_rules(
        &base.join("fixture/fail"),
        Some(&base.join("configs/catalog.yml")),
    )
    .unwrap();
    assert_eq!(
        fail.iter()
            .filter(|finding| finding.rule == "postgres-column-check-constraints")
            .count(),
        27
    );
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-column-check-constraints"
                && finding.target.as_deref() == Some("column:metrics.missing_count")
        }),
        "{fail:?}"
    );

    let allowed = run_filesystem_rules(
        &base.join("fixture/fail"),
        Some(&base.join("configs/allow.yml")),
    )
    .unwrap();
    assert_eq!(
        allowed
            .iter()
            .filter(|finding| finding.rule == "postgres-column-check-constraints")
            .count(),
        26
    );
    assert!(allowed
        .iter()
        .all(|finding| finding.target.as_deref() != Some("column:metrics.missing_count")));

    let stale = run_filesystem_rules(
        &base.join("fixture/fail"),
        Some(&base.join("configs/stale-allow.yml")),
    )
    .unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-column-check-constraints"
                && finding.target.as_deref() == Some("column:metrics.ge_count")
                && finding
                    .message
                    .contains("stale postgres-column-check-constraints allow entry")
        }),
        "{stale:?}"
    );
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

#[test]
fn prepared_materialized_view_shape_dispatch_preserves_findings_and_view_paths() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-materialized-view-shape");
    let fail = run_filesystem_rules(
        &base.join("fixture/fail"),
        Some(&base.join("configs/default.yml")),
    )
    .unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-materialized-view-shape"
                && finding.target.as_deref() == Some("materialized-view:bad_unbounded")
        }),
        "{fail:?}"
    );

    let view_paths = run_filesystem_rules(
        &base.join("fixture/view-read-path"),
        Some(&base.join("configs/advisory.yml")),
    )
    .unwrap();
    assert_eq!(
        view_paths
            .iter()
            .filter(|finding| finding.rule == "postgres-materialized-view-shape")
            .count(),
        5
    );
    assert!(view_paths.iter().any(|finding| finding
        .message
        .contains("records via view wrapper_view -> view some_view;")));
}

#[test]
fn prepared_status_with_lifecycle_timestamps_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-status-with-lifecycle-timestamps/fixture");
    let fail = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-status-with-lifecycle-timestamps"
                && finding.target.as_deref() == Some("table:deliveries")
        }),
        "{fail:?}"
    );

    let stale = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-status-with-lifecycle-timestamps"
                && finding.target.as_deref() == Some("table:missing")
                && finding.message.contains(
                    "stale postgres-status-with-lifecycle-timestamps allow entry: table:missing",
                )
        }),
        "{stale:?}"
    );
}

#[test]
fn prepared_polymorphic_target_dispatch_preserves_findings_and_stale_allow() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-polymorphic-target");
    let root = base.join("fixture/fail");
    let fail = run_filesystem_rules(&root, Some(&base.join("configs/catalog.yml"))).unwrap();
    assert_eq!(
        fail.iter()
            .filter(|finding| finding.rule == "postgres-polymorphic-target")
            .count(),
        6
    );
    let stale = run_filesystem_rules(&root, Some(&base.join("configs/stale-allow.yml"))).unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-polymorphic-target"
                && finding.target.as_deref() == Some("column:bookmarks.owner_id")
                && finding.message.contains(
                    "stale postgres-polymorphic-target allow entry: column:bookmarks.owner_id",
                )
        }),
        "{stale:?}"
    );
}
