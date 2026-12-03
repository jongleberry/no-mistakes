use super::PostgresCatalogCoverage;

/// A double-quoted PostgreSQL identifier, safe for any schema name.
pub(super) fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// An `E''` string literal that is correct whatever `standard_conforming_strings` is.
fn quote_literal(value: &str) -> String {
    format!("E'{}'", value.replace('\\', "\\\\").replace('\'', "''"))
}

/// The whole read-only script for one schema and coverage.
///
/// The selected schema stays visible for deparsing, so local types and expressions keep
/// their established spelling. The query qualifies the catalog names it executes.
pub(super) fn catalog_query_with_search_path(
    schema: &str,
    coverage: PostgresCatalogCoverage,
    search_path_schemas: &[String],
) -> String {
    let complete = coverage == PostgresCatalogCoverage::Complete;
    let evidence = if search_path_schemas.is_empty() {
        String::new()
    } else {
        let requested = search_path_schemas
            .iter()
            .map(|name| format!("({})", quote_literal(name)))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            " OPERATOR(pg_catalog.||) pg_catalog.jsonb_build_object('searchPathEvidence', (\
             SELECT pg_catalog.jsonb_object_agg(requested.name, CASE WHEN n.oid IS NULL OR NOT pg_catalog.has_schema_privilege(n.oid, 'USAGE') THEN 'null'::pg_catalog.jsonb \
             ELSE COALESCE((SELECT pg_catalog.jsonb_agg(c.relname ORDER BY c.relname) FROM pg_catalog.pg_class c \
             WHERE c.relnamespace OPERATOR(pg_catalog.=) n.oid), '[]'::pg_catalog.jsonb) END) \
             FROM (VALUES {requested}) requested(name) \
             LEFT JOIN pg_catalog.pg_namespace n ON n.nspname OPERATOR(pg_catalog.=) requested.name))"
        )
    };
    // The schema is substituted last: its text must never be scanned for placeholders.
    let query = include_str!("catalog.sql")
        .replace(
            "__COVERAGE__",
            if complete { "'complete'" } else { "'ordering'" },
        )
        .replace("__COMPLETE__", if complete { "true" } else { "false" })
        .replace("__SEARCH_PATH_EVIDENCE__", &evidence)
        .replace("__SCHEMA__", &quote_literal(schema));
    format!(
        "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;\n\
         SET LOCAL standard_conforming_strings = on;\n\
         SET LOCAL statement_timeout = '30s';\n\
         SET LOCAL client_encoding = 'UTF8';\n\
         SET LOCAL TimeZone = 'UTC';\n\
         SET LOCAL search_path = pg_catalog, {};\n\
         {query}COMMIT;\n",
        quote_identifier(schema)
    )
}
