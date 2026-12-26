use super::qualify_expression;
use crate::conflict_ordering::analysis::findings_for_sql;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::analyze_conflict_inserts;

#[test]
fn qualifies_bare_column_references_inside_order_by_expressions() {
    let schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "users": {
                "indexes": {
                    "users_email_lower": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": false,
                        "constraintBacked": false,
                        "valid": true,
                        "ready": true,
                        "keys": [{ "expression": "lower(email)", "descending": false, "nullsFirst": false }],
                        "includedColumns": [],
                        "predicate": null
                    }
                }
            }
        }
    });
    let catalog = SchemaCatalog::from_json(&schema.to_string()).unwrap();

    for sql in [
        "INSERT INTO users (email) SELECT * FROM unnest($1::text[]) AS s(email) ORDER BY lower(email) ON CONFLICT ((lower(email))) DO NOTHING",
        "INSERT INTO users (email) SELECT * FROM unnest($1::text[]) AS s(email) ORDER BY lower(s.email) ON CONFLICT ((lower(email))) DO NOTHING",
        "INSERT INTO users (email) SELECT s.email FROM unnest($1::text[]) AS s(email) ORDER BY lower(email) ON CONFLICT ((lower(email))) DO NOTHING",
    ] {
        let findings = findings_for_sql("q.ts", 1, sql, &catalog, true);
        assert!(findings.is_empty(), "{sql}: {findings:?}");
    }

    let source = analyze_conflict_inserts(
        "INSERT INTO users (email) SELECT * FROM unnest($1::text[]) AS s(email) ORDER BY lower(email) ON CONFLICT ((lower(email))) DO NOTHING",
    )
    .unwrap()
    .remove(0)
    .source;
    assert_eq!(
        qualify_expression("coalesce(email, '')", &source).as_deref(),
        Some("coalesce(s.email, '')")
    );
    assert_eq!(
        qualify_expression("lower(email)::text", &source).as_deref(),
        Some("lower(s.email)::TEXT")
    );
    assert_eq!(
        qualify_expression("lower(email) = 'a'", &source).as_deref(),
        Some("lower(s.email) = 'a'")
    );
    assert_eq!(
        qualify_expression("lower(value => email)", &source).as_deref(),
        Some("lower(value => s.email)")
    );
    assert_eq!(qualify_expression("lower(other.email)", &source), None);
    assert_eq!(qualify_expression("count(*)", &source), None);
    assert_eq!(qualify_expression("current_timestamp", &source), None);
}

#[test]
fn routes_nested_wildcard_sources_through_unanalyzable_policy() {
    let schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "items": {
                "indexes": {
                    "items_pkey": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": true,
                        "constraintBacked": true,
                        "valid": true,
                        "ready": true,
                        "keys": [{ "expression": "id", "descending": false, "nullsFirst": false }],
                        "includedColumns": [],
                        "predicate": null
                    }
                }
            }
        }
    });
    let catalog = SchemaCatalog::from_json(&schema.to_string()).unwrap();

    for sql in [
        "INSERT INTO items (id) (SELECT * FROM pending_items ORDER BY 1) ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM a UNION ALL SELECT id FROM b ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT id FROM a UNION ALL SELECT * FROM b ON CONFLICT (id) DO NOTHING",
    ] {
        let reported = findings_for_sql("q.ts", 1, sql, &catalog, true);
        assert_eq!(reported.len(), 1, "{sql}: {reported:?}");
        assert_eq!(reported[0].target.as_deref(), Some("unanalyzable-sql"), "{sql}");
        assert!(
            findings_for_sql("q.ts", 1, sql, &catalog, false).is_empty(),
            "{sql} should be omitted when fail_unanalyzable is false"
        );
    }

    let non_wildcard =
        "INSERT INTO items (id) (SELECT id FROM pending_items ORDER BY 1) ON CONFLICT (id) DO NOTHING";
    let findings = findings_for_sql("q.ts", 1, non_wildcard, &catalog, false);
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0].target.as_deref(),
        Some("unresolved-source-order")
    );
}
