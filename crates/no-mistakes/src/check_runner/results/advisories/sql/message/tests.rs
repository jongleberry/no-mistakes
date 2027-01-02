use super::*;
use no_mistakes::codebase::postgres::EmbeddedSqlOptions;

fn row(rule: &str, reasons: &[&str]) -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: EmbeddedSqlOptions::default(),
        rule: rule.into(),
        application: None,
        subcheck: "first".into(),
        file: "missing.ts".into(),
        span: (0, 1),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: reasons.iter().map(|s| (*s).into()).collect(),
    }
}

#[test]
fn translates_rule_wording_placeholders_and_prose_prefixes() {
    let format_one = |rule: &str, reasons: &[&str]| {
        let r = row(rule, reasons);
        format_advisory(&r, &[&r], 2, false, false)
    };
    for rule in [
        "postgres-no-offset",
        "postgres-idempotent-insert",
        "postgres-lock-ordering",
        "postgres-conflict-ordering",
        "postgres-explicit-columns",
        "postgres-bounded-statements",
        "postgres-sql-shape-policy",
        "postgres-sql-statement-policy",
        "postgres-required-predicates",
        "postgres-generated-column-predicates",
        "postgres-no-generated-column-writes",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-test-state-mutation",
        "postgres-no-transformed-uuid-predicates",
        "postgres-other",
    ] {
        let text = format_one(rule, &["opaque-sql-tail", "unresolved-sql-fragment"]);
        assert!(
            !text.contains("opaque-sql-tail")
                && !text.contains("unresolved-sql-fragment")
                && !text.contains("unanalyzableSql: ignore"),
            "{rule}: {text}"
        );
        let inv_text = format_one(rule, &["invalid-sql"]);
        assert!(
            !inv_text.contains("invalid-sql") && !inv_text.contains("unanalyzableSql: ignore"),
            "{rule}: {inv_text}"
        );
    }
    let text = format_one(
        "postgres-sql-shape-policy",
        &[
            "SQL could not be analyzed",
            "unknown-relation-width: SELECT * spans 1 to 2",
            "unknown-row-wildcard: expand explicit columns",
            "First sentence.",
            "SQL is unanalyzable at effort low; pass a literal",
        ],
    );
    assert!(
        text.contains("SQL could not be parsed for shape policy")
            && text.contains("unanalyzable: ignore"),
        "{text}"
    );
    assert!(
        text.contains("SELECT * spans 1 to 2")
            && text.contains("expand explicit columns")
            && text.contains("First sentence. "),
        "{text}"
    );
    assert!(
        !text.contains("unknown-relation-width:") && !text.contains("unknown-row-wildcard:"),
        "{text}"
    );
    assert!(
        text.ends_with("SQL is unanalyzable at effort low; pass a literal"),
        "{text}"
    );

    let conflict_native = format_one(
        "postgres-conflict-ordering",
        &["SQL could not be analyzed for canonical conflict ordering"],
    );
    assert!(
        conflict_native.contains("keep INSERT ... ON CONFLICT SQL statically parseable"),
        "{conflict_native}"
    );
    let view_kind = format_one(
        "postgres-no-duplicate-keyed-lookups",
        &["Cannot classify the view as plain or materialized: view_missing"],
    );
    assert!(
        view_kind.contains("schemaCatalogPath or the explicit views lists")
            && view_kind.contains("view_missing"),
        "{view_kind}"
    );
    let view_cols = format_one(
        "postgres-no-duplicate-keyed-lookups",
        &["Cannot verify unqualified column ownership or ID aliases for the view: view_missing"],
    );
    assert!(
        view_cols.contains("qualify the column references") && view_cols.contains("view_missing"),
        "{view_cols}"
    );

    assert!(
        format_one("postgres-no-offset", &["sql-variants-truncated"])
            .contains("per-site exploration limit")
    );
    let bounded_text = format_one("postgres-bounded-statements", &["unknown-relation"]);
    assert!(
        bounded_text.contains("viewBounds")
            && bounded_text.contains("unanalyzable: ignore")
            && !bounded_text.contains("missing from the schema catalog"),
        "{bounded_text}"
    );
    assert!(
        format_one("postgres-explicit-columns", &["unknown-relation"])
            .contains("postgresCatalog.sqlInclude")
    );

    assert_eq!(
        replace_placeholders(
            "WHERE id = sql_placeholder_1 AND x = sql_placeholder_12 AND a = audit_sql_placeholder_1 AND b = sql_placeholder_0 AND c = sql_placeholder_archive"
        ),
        "WHERE id = ${\u{2026}} AND x = ${\u{2026}} AND a = audit_${\u{2026}} AND b = sql_placeholder_0 AND c = sql_placeholder_archive"
    );

    let format_file = |file: &str, rule: &str, reasons: &[&str]| {
        let mut r = row(rule, reasons);
        r.file = file.into();
        format_advisory(&r, &[&r], 2, false, false)
    };
    for file in ["src/db.py", "src/Db.cs", "src/db.rs", "src/Db.swift"] {
        let text = format_file(file, "postgres-no-offset", &["opaque-sql-tail"]);
        assert!(!text.contains("trusted tagged template"), "{file}: {text}");
    }
    let ts_text = format_file("src/db.ts", "postgres-no-offset", &["opaque-sql-tail"]);
    assert!(ts_text.contains("trusted tagged template"), "{ts_text}");
    assert!(
        format_one("postgres-idempotent-insert", &["unknown-schema-table"])
            .contains("partitioned parent")
    );
    let mutation = "postgres-no-test-state-mutation";
    assert!(format_one(mutation, &["opaque-sql-tail"]).contains("bind values separately"));
    assert!(format_one(mutation, &["invalid-sql"]).contains("Split the query"));
    for rule in ["postgres-conflict-ordering", mutation] {
        for reason in ["opaque-sql-tail", "invalid-sql"] {
            let text = format_one(rule, &[reason]);
            assert!(
                text.contains("unanalyzable: ignore"),
                "{rule}/{reason}: {text}"
            );
        }
    }
}

#[test]
fn shared_fragment_rewrite_starts_a_new_sentence_after_actionable_prose() {
    let rewritten = format!(
        "unresolved interpolated relation for RETURNING * in SQL fragment. {FRAGMENT_REWRITE}"
    );
    let verdict = row(
        "postgres-explicit-columns",
        &[
            rewritten.as_str(),
            "unresolved relation `set` for RETURNING * in SQL fragment; list explicit columns or make the relation and its output columns statically visible",
        ],
    );
    let text = format_advisory(&verdict, &[&verdict], 2, false, false);
    assert!(
        text.contains("statically visible. Replace the wildcard"),
        "{text}"
    );
}
