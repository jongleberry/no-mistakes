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

#[test]
fn normalizes_expected_expressions_and_preserves_quoted_column_case() {
    let users_schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "users": {
                "indexes": {
                    "users_email_key": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": false,
                        "constraintBacked": false,
                        "valid": true,
                        "ready": true,
                        "keys": [{ "expression": "email", "descending": false, "nullsFirst": false }],
                        "includedColumns": [],
                        "predicate": null
                    }
                }
            },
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
    let catalog = SchemaCatalog::from_json(&users_schema.to_string()).unwrap();

    for mixed_projection in [
        "INSERT INTO users (email, original_email) SELECT lower(email), s.email FROM unnest($1::text[]) AS s(email) ORDER BY lower(email) ON CONFLICT (email) DO NOTHING",
        "INSERT INTO users (email, original_email) SELECT lower(email) AS normalized, s.email FROM unnest($1::text[]) AS s(email) ORDER BY normalized ON CONFLICT (email) DO NOTHING",
        "INSERT INTO users (email, original_email) SELECT lower(email), s.email FROM unnest($1::text[]) AS s(email) ORDER BY 1 ON CONFLICT (email) DO NOTHING",
    ] {
        assert!(
            findings_for_sql("q.ts", 1, mixed_projection, &catalog, true).is_empty(),
            "{mixed_projection}: expected and actual must normalize identically"
        );
    }

    let quoted_alias =
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"Id\") ORDER BY \"Id\" ON CONFLICT (id) DO NOTHING";
    assert!(
        findings_for_sql("q.ts", 1, quoted_alias, &catalog, true).is_empty(),
        "quoted column alias must preserve case"
    );

    let quoted_wrong_case =
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"Id\") ORDER BY id ON CONFLICT (id) DO NOTHING";
    let findings = findings_for_sql("q.ts", 1, quoted_wrong_case, &catalog, true);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("noncanonical-order"));

    let quoted_qualifier =
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS \"Order\"(\"Id\") ORDER BY \"Id\" ON CONFLICT (id) DO NOTHING";
    assert!(
        findings_for_sql("q.ts", 1, quoted_qualifier, &catalog, true).is_empty(),
        "quoted table alias must preserve case"
    );

    for quoted_simple in [
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(id) ORDER BY s.\"id\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(id) ORDER BY \"s\".\"id\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) ORDER BY \"unnest\".\"unnest\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT s.\"id\" FROM unnest($1::uuid[]) AS s(id) ORDER BY s.id ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT s.\"id\" FROM unnest($1::uuid[]) AS s(id) ORDER BY id ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT id FROM pending_items ORDER BY \"id\" ON CONFLICT (id) DO NOTHING",
    ] {
        assert!(
            findings_for_sql("q.ts", 1, quoted_simple, &catalog, true).is_empty(),
            "{quoted_simple}: quoted simple identifiers must match unquoted form"
        );
    }

    let quoted_upper_mismatch =
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(id) ORDER BY s.\"Id\" ON CONFLICT (id) DO NOTHING";
    let upper_findings = findings_for_sql("q.ts", 1, quoted_upper_mismatch, &catalog, true);
    assert_eq!(upper_findings.len(), 1);
    assert_eq!(
        upper_findings[0].target.as_deref(),
        Some("noncanonical-order")
    );
}

#[test]
fn canonicalizes_keyword_column_identifiers_on_both_sides() {
    let schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "items": {
                "indexes": {
                    "items_id_key": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": false,
                        "constraintBacked": false,
                        "valid": true,
                        "ready": true,
                        "keys": [{ "expression": "id", "descending": false, "nullsFirst": false }],
                        "includedColumns": [],
                        "predicate": null
                    }
                },
                "uniqueConstraints": {},
                "primaryKey": null
            }
        },
        "views": {},
        "enums": {},
        "extensions": {},
        "functions": {},
        "policies": {}
    });
    let catalog = SchemaCatalog::from_json(&schema.to_string()).unwrap();

    let source = analyze_conflict_inserts(
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.user ON CONFLICT (id) DO NOTHING",
    )
    .unwrap()
    .remove(0)
    .source;
    assert_eq!(
        qualify_expression("s.user", &source),
        Some("s.\"user\"".to_string())
    );
    assert_eq!(qualify_expression("s.\"user\"", &source), None);

    for matching in [
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.user ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.USER ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.\"user\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY \"user\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT s.user FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.\"user\" ON CONFLICT (id) DO NOTHING",
    ] {
        assert!(
            findings_for_sql("q.ts", 1, matching, &catalog, true).is_empty(),
            "{matching}: keyword column name must match across quoted and unquoted forms"
        );
    }

    for wrong_case in [
        "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.\"USER\" ON CONFLICT (id) DO NOTHING",
        "INSERT INTO items (id) SELECT s.user FROM unnest($1::uuid[]) AS s(\"user\") ORDER BY s.\"USER\" ON CONFLICT (id) DO NOTHING",
    ] {
        let findings = findings_for_sql("q.ts", 1, wrong_case, &catalog, true);
        assert_eq!(findings.len(), 1, "{wrong_case}");
        assert_eq!(
            findings[0].target.as_deref(),
            Some("noncanonical-order"),
            "{wrong_case}"
        );
    }
}
