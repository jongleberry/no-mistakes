const RULES: &[(&str, &str, Option<&str>)] = &[
    (
        "postgres-no-offset",
        "executed SQL is not statically recoverable, so an OFFSET in a dynamic SELECT cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        None,
    ),
    (
        "postgres-idempotent-insert",
        "executed INSERT SQL is not statically recoverable; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        None,
    ),
    (
        "postgres-lock-ordering",
        "executed SQL is not statically recoverable, so a FOR UPDATE lock and its row order cannot be checked for ABBA deadlocks; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        None,
    ),
    (
        "postgres-conflict-ordering",
        "keep executor SQL statically recoverable so canonical ON CONFLICT ordering can be checked, or set unanalyzable: ignore",
        Some("keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked, or set unanalyzable: ignore"),
    ),
    (
        "postgres-explicit-columns",
        "executed SQL is not statically recoverable for explicit columns; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("SQL could not be parsed for explicit columns; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-bounded-statements",
        "executed SQL is not statically recoverable for bounded statements; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("SQL could not be parsed for bounded statements; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-sql-shape-policy",
        "executed SQL is not statically recoverable for shape policy; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("SQL could not be parsed for shape policy; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-sql-statement-policy",
        "executed SQL is not statically recoverable for statement policy; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("executed SQL could not be parsed for statement policy; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-required-predicates",
        "executed SQL is not statically recoverable for required predicates; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("SQL could not be parsed for required predicates; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-generated-column-predicates",
        "executed SQL is not statically recoverable for generated column predicates; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        Some("SQL could not be parsed for generated column predicates; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
    (
        "postgres-no-generated-column-writes",
        "executed SQL is not statically recoverable, so a write to a generated or trigger-maintained column cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzable: ignore",
        None,
    ),
    (
        "postgres-no-duplicate-keyed-lookups",
        "executed SQL is not statically recoverable, so duplicate keyed lookups cannot be checked; write each query shape as a SQL literal and bind runtime values as parameters, or set unanalyzable: ignore",
        Some("SQL could not be parsed, so duplicate keyed lookups cannot be checked; make it a complete PostgreSQL statement, in every branch if assembled conditionally, or set unanalyzable: ignore"),
    ),
    (
        "postgres-no-test-state-mutation",
        "executed test SQL is not statically recoverable, so database state mutation cannot be ruled out. Use a SQL literal or trusted tagged template for each branch. Keep table and column names in the SQL and bind values separately. To ignore unproven SQL, set unanalyzable: ignore",
        Some("executed test SQL could not be parsed, so database state mutation cannot be ruled out. Split the query into individual statements and simplify unsupported syntax. To ignore unproven SQL, set unanalyzable: ignore"),
    ),
    (
        "postgres-no-transformed-uuid-predicates",
        "cannot determine whether this predicate transforms a UUID column; use statically recoverable SQL and an unambiguous catalog-backed column reference, or set unanalyzable: ignore",
        Some("SQL could not be parsed, so a predicate that transforms a UUID column cannot be ruled out; rewrite it as parseable SQL, or set unanalyzable: ignore"),
    ),
];

pub(super) fn unrecoverable_sql(rule: &str) -> Option<&'static str> {
    RULES
        .iter()
        .find(|(id, _, _)| *id == rule)
        .map(|(_, text, _)| *text)
}

pub(crate) fn unparsed_sql(rule: &str) -> Option<&'static str> {
    RULES
        .iter()
        .find(|(id, _, _)| *id == rule)
        .and_then(|(_, _, text)| *text)
}
