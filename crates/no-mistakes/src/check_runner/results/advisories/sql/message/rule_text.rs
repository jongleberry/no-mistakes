pub(super) fn unrecoverable_sql(rule: &str) -> Option<&'static str> {
    match rule {
        "postgres-no-offset" => Some(
            "executed SQL is not statically recoverable, so an OFFSET in a dynamic SELECT cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-idempotent-insert" => Some(
            "executed INSERT SQL is not statically recoverable; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-lock-ordering" => Some(
            "executed SQL is not statically recoverable, so a FOR UPDATE lock and its row order cannot be checked for ABBA deadlocks; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-conflict-ordering" => Some(
            "keep executor SQL statically recoverable so canonical ON CONFLICT ordering can be checked",
        ),
        "postgres-explicit-columns" => Some(
            "executed SQL is not statically recoverable for explicit columns; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-bounded-statements" => Some(
            "executed SQL is not statically recoverable for bounded statements; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-sql-shape-policy" => Some(
            "executed SQL is not statically recoverable for shape policy; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-sql-statement-policy" => Some(
            "executed SQL is not statically recoverable for statement policy; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-required-predicates" => Some(
            "executed SQL is not statically recoverable for required predicates; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-generated-column-predicates" => Some(
            "executed SQL is not statically recoverable for generated column predicates; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-no-generated-column-writes" => Some(
            "executed SQL is not statically recoverable, so a write to a generated or trigger-maintained column cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
        ),
        "postgres-no-duplicate-keyed-lookups" => Some(
            "executed SQL is not statically recoverable, so duplicate keyed lookups cannot be checked; pass static SQL or set unanalyzable: ignore",
        ),
        "postgres-no-test-state-mutation" => Some(
            "executed test SQL is not statically recoverable, so database state mutation cannot be ruled out; pass a SQL literal or trusted tagged template",
        ),
        "postgres-no-transformed-uuid-predicates" => Some(
            "cannot determine whether this predicate transforms a UUID column; use statically recoverable SQL and an unambiguous catalog-backed column reference, or set unanalyzableSql: ignore",
        ),
        _ => None,
    }
}

pub(super) fn unparsed_sql(rule: &str) -> Option<&'static str> {
    match rule {
        "postgres-sql-statement-policy" => Some(
            "executed SQL could not be parsed for statement policy; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-conflict-ordering" => Some(
            "keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked",
        ),
        "postgres-no-duplicate-keyed-lookups" => Some(
            "SQL could not be parsed, so duplicate keyed lookups cannot be checked; rewrite it as parseable SQL, or set unanalyzable: ignore",
        ),
        "postgres-no-test-state-mutation" => Some(
            "executed test SQL could not be parsed, so database state mutation cannot be ruled out; rewrite it as parseable SQL",
        ),
        "postgres-no-transformed-uuid-predicates" => Some(
            "SQL could not be parsed, so a predicate that transforms a UUID column cannot be ruled out; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-sql-shape-policy" => Some(
            "SQL could not be parsed for shape policy; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-bounded-statements" => Some(
            "SQL could not be parsed for bounded statements; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-explicit-columns" => Some(
            "SQL could not be parsed for explicit columns; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-required-predicates" => Some(
            "SQL could not be parsed for required predicates; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        "postgres-generated-column-predicates" => Some(
            "SQL could not be parsed for generated column predicates; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        ),
        _ => None,
    }
}
