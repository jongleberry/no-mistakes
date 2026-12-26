use super::Columns;
use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog, SqlVerdictStatus};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[test]
fn expression_indexes_and_outer_join_residuals_preserve_driving_controls() {
    let root = fixture().join("access-paths");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let columns = Columns::new(&catalog);
    for (name, expected) in [
        ("expression-pass.sql", SqlVerdictStatus::ProvenClear),
        ("expression-positive.sql", SqlVerdictStatus::Violation),
        (
            "expression-parentheses-pass.sql",
            SqlVerdictStatus::ProvenClear,
        ),
        (
            "expression-parentheses-positive.sql",
            SqlVerdictStatus::Violation,
        ),
        ("outer-residual.sql", SqlVerdictStatus::Abstain),
        ("outer-positive.sql", SqlVerdictStatus::Violation),
    ] {
        let source = std::fs::read_to_string(root.join(name)).unwrap();
        let facts = extract_sql_statement_facts(&source);
        assert!(!facts.parse_failed, "{name}");
        let mut lines = BTreeMap::<_, Vec<_>>::new();
        for use_ in facts.transformed_column_uses {
            lines.entry(use_.line).or_default().push(use_);
        }
        assert_eq!(lines.len(), source.lines().count(), "{name}");
        for (line, uses) in lines {
            for use_ in &uses {
                if let Some(first) = uses
                    .iter()
                    .find(|other| other.expression_site == use_.expression_site)
                {
                    assert!(std::sync::Arc::ptr_eq(&first.expression, &use_.expression));
                    assert!(std::sync::Arc::ptr_eq(
                        &first.expression_relations,
                        &use_.expression_relations
                    ));
                }
            }
            assert_eq!(
                columns.judge(&uses).status,
                expected,
                "{name}:{line}: {uses:?}"
            );
        }
    }
}

#[test]
fn grouped_outer_joins_keep_residual_uncertainty_and_driving_findings() {
    let root = fixture().join("access-paths");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let columns = Columns::new(&catalog);
    let source = std::fs::read_to_string(root.join("outer-grouped.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert!(!facts.parse_failed, "{facts:#?}");
    let mut lines = BTreeMap::<_, Vec<_>>::new();
    for use_ in facts.transformed_column_uses {
        lines.entry(use_.line).or_default().push(use_);
    }
    let expected = [
        (1, SqlVerdictStatus::Abstain, true),
        (2, SqlVerdictStatus::Abstain, true),
        (3, SqlVerdictStatus::Abstain, true),
        (4, SqlVerdictStatus::Abstain, true),
        (5, SqlVerdictStatus::Abstain, true),
        (6, SqlVerdictStatus::Abstain, true),
        (7, SqlVerdictStatus::Abstain, true),
        (8, SqlVerdictStatus::Abstain, true),
        (9, SqlVerdictStatus::Violation, false),
        (10, SqlVerdictStatus::Violation, false),
        (11, SqlVerdictStatus::Violation, false),
        (12, SqlVerdictStatus::Violation, false),
        (13, SqlVerdictStatus::Violation, true),
        (14, SqlVerdictStatus::Violation, false),
        (15, SqlVerdictStatus::Abstain, false),
        (16, SqlVerdictStatus::Violation, false),
        (17, SqlVerdictStatus::Violation, false),
        (18, SqlVerdictStatus::Violation, false),
    ];
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    for (line, status, residual) in expected {
        let uses = lines.get(&line).unwrap_or_else(|| panic!("line {line}"));
        let sql = source.lines().nth(line - 1).unwrap_or("");
        assert_eq!(
            columns.judge(uses).status,
            status,
            "line {line}: {sql}: {uses:?}"
        );
        assert_eq!(
            uses.iter().any(|use_| use_.outer_join_residual),
            residual,
            "line {line}: {sql}"
        );
        for use_ in uses.iter().filter(|use_| use_.outer_join_residual) {
            assert_eq!(
                columns.resolve(use_).unwrap_err(),
                no_mistakes_postgres_engine::SqlResidualReason::OuterJoinResidualFilter,
                "line {line}: {sql}"
            );
        }
        if line == 15 {
            assert!(uses.iter().all(|use_| {
                columns.resolve(use_).unwrap_err()
                    == no_mistakes_postgres_engine::SqlResidualReason::UnresolvedColumnOwner
            }));
        }
    }
}

fn catalog(name: &str) -> SchemaCatalog {
    let root = fixture();
    SchemaCatalog::from_json(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
}

#[test]
fn joined_views_preserve_probe_direction_and_mirrored_transforms() {
    let catalog = catalog("joined-view-schema.json");
    let columns = Columns::new(&catalog);
    for status in ["pass", "positive"] {
        let source =
            std::fs::read_to_string(fixture().join(format!("joined-view-{status}.sql"))).unwrap();
        let facts = extract_sql_statement_facts(&source);
        assert!(!facts.parse_failed);
        assert_eq!(facts.transformed_column_uses.len(), 6);
        for use_ in &facts.transformed_column_uses {
            let (table, report) = columns.resolve(use_).unwrap();
            assert_eq!(report, status == "positive", "{status}: {use_:?}");
            if report {
                assert!(matches!(table, "plain_view" | "lateral_view" | "view_join"));
            } else {
                assert_eq!(table, "a");
            }
        }
    }
}

#[test]
fn joined_view_projection_ownership_remains_unambiguous() {
    let catalog = catalog("joined-view-ownership-schema.json");
    let columns = Columns::new(&catalog);
    let source = std::fs::read_to_string(fixture().join("joined-view-ownership.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert!(!facts.parse_failed);
    assert_eq!(facts.transformed_column_uses.len(), 36);
    for use_ in &facts.transformed_column_uses {
        assert_eq!(
            columns.resolve(use_).unwrap().1,
            use_.line > 7,
            "projection on line {}: {use_:?}",
            use_.line,
        );
    }
}

#[test]
fn legacy_view_output_names_exclude_false_uuid_owners() {
    let catalog = catalog("joined-view-ownership-schema.json");
    let columns = Columns::new(&catalog);
    let source = std::fs::read_to_string(fixture().join("legacy-view-ownership.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert!(!facts.parse_failed);
    let actual: Vec<_> = facts
        .transformed_column_uses
        .iter()
        .map(|use_| (use_.line, columns.resolve(use_)))
        .collect();
    assert_eq!(
        actual,
        [
            (1, Ok(("a", true))),
            (
                2,
                Err(no_mistakes_postgres_engine::SqlResidualReason::UnresolvedColumnOwner)
            ),
        ],
    );
}

pub(super) fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-transformed-uuid-predicates/fixture")
}
#[test]
fn followup_probes_require_proven_uuid_columns_at_the_catalog_boundary() {
    let root = fixture();
    let catalog = SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("probe-followup-schema.json")).unwrap(),
    )
    .unwrap();
    let columns = Columns::new(&catalog);
    for kind in ["view", "distinct", "null"] {
        for status in ["pass", "positive"] {
            let name = format!("probe-followup-{kind}-{status}.sql");
            let source = std::fs::read_to_string(root.join(&name)).unwrap();
            let facts = extract_sql_statement_facts(&source);
            assert!(!facts.parse_failed, "{name}");
            let mut reported = std::collections::BTreeSet::new();
            for fact in &facts.transformed_column_uses {
                if !matches!(columns.resolve(fact), Ok((_, false))) {
                    reported.insert(fact.line);
                }
            }
            if status == "pass" {
                assert!(reported.is_empty(), "{name}: {reported:?}");
            } else {
                let expected: std::collections::BTreeSet<_> =
                    (1..=source.lines().count()).collect();
                assert_eq!(reported, expected, "{name}");
            }
        }
    }
}

#[test]
fn view_projection_controls_preserve_unknown_and_ambiguous_probe_keys() {
    let root = fixture();
    let catalog = SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("view-projection-controls.json")).unwrap(),
    )
    .unwrap();
    let columns = Columns::new(&catalog);
    let source = std::fs::read_to_string(root.join("view-projection-controls.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert!(!facts.parse_failed);
    assert_eq!(
        facts.transformed_column_uses.len(),
        source.lines().count() * 2
    );
    for use_ in &facts.transformed_column_uses {
        assert_eq!(
            columns.resolve(use_).unwrap().1,
            use_.line > 8 && use_.line != 16,
            "view projection on line {}: {use_:?}",
            use_.line,
        );
    }
}

#[test]
fn view_probes_require_source_schema_identity_and_unmodified_wildcards() {
    let root = fixture();
    let catalog = SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("view-identity-controls.json")).unwrap(),
    )
    .unwrap();
    for view in catalog.views() {
        assert!(
            no_mistakes_postgres_sql::parse_postgres_sql(&view.definition).is_ok(),
            "{} must exercise a parsed but unproven view",
            view.name
        );
    }
    let columns = Columns::new(&catalog);
    let source = std::fs::read_to_string(root.join("view-identity-controls.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert!(!facts.parse_failed);
    assert_eq!(facts.transformed_column_uses.len(), 4);
    for use_ in &facts.transformed_column_uses {
        assert!(columns.resolve(use_).unwrap().1, "{use_:?}");
    }
}

#[test]
fn untyped_view_outputs_preserve_source_uuid_type_independently_of_probe_key() {
    use super::evaluate::view_columns::{mapped, ColumnUuid};

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/catalog-view-ownership");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let mut tables = BTreeMap::new();
    tables.insert(
        "items",
        BTreeMap::from([(
            "token".to_string(),
            ColumnUuid {
                uuid: true,
                probe_key: false,
            },
        )]),
    );
    let expected = ColumnUuid {
        uuid: true,
        probe_key: false,
    };
    for view_name in ["legacy_records", "partially_typed_records"] {
        let view = catalog.view_relation(view_name).unwrap();
        let projected = mapped(&catalog, view, &tables).unwrap();
        assert_eq!(projected.get("token"), Some(&expected), "{view_name}");
    }
    let view = catalog.view_relation("partially_typed_records").unwrap();
    assert!(mapped(&catalog, view, &BTreeMap::new()).unwrap().is_empty());
}

#[test]
fn findings_preserve_rewrite_guidance_for_each_predicate_shape() {
    for (file, table, expected) in [
        (
            "access-paths/single-row.sql",
            "single_row_items",
            "a row cast containing UUID column single_row_items.post_id",
        ),
        (
            "probe-followup-null-positive.sql",
            "accounts",
            "for a residual filter",
        ),
        (
            "comparison-review.sql",
            "children",
            "compares wrapped columns from different relations",
        ),
    ] {
        let sql = std::fs::read_to_string(fixture().join(file)).unwrap();
        let facts = extract_sql_statement_facts(&sql);
        assert!(!facts.parse_failed);
        let messages: Vec<_> = facts
            .transformed_column_uses
            .iter()
            .map(|usage| super::finding(file, table, usage).message)
            .collect();
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{file}: {messages:?}"
        );
    }
}

#[test]
fn runtime_inventory_abstention_names_the_missing_evidence() {
    let runtime =
        super::unknown_for_reason("query.sql", 3, super::UNOBSERVED_RUNTIME_INDEX_INVENTORY);
    assert!(runtime.message.contains("schemaCatalogPath"));
    let other = super::unknown_for_reason("query.sql", 3, "unresolved-column-owner");
    assert!(other.message.contains("unambiguous catalog-backed column"));
    for finding in [runtime, other] {
        assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
        assert_eq!(finding.line, 3);
    }
}
