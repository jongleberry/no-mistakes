use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;

pub(in super::super) fn query_annotation_prefix<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
    options: &crate::postgres::EmbeddedSqlOptions,
    span: (u32, u32),
) -> Option<&'a Option<String>> {
    facts
        .ts
        .get(path)?
        .postgres()
        .query_annotation
        .iter()
        .find(|(profile, _)| profile == options)?
        .1
        .calls
        .get(&span)
}

pub(in super::super) fn proven_query_annotation_prefix<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
    options: &crate::postgres::EmbeddedSqlOptions,
    span: (u32, u32),
) -> Option<&'a Option<String>> {
    let qfacts = &facts
        .ts
        .get(path)?
        .postgres()
        .query_annotation
        .iter()
        .find(|(profile, _)| profile == options)?
        .1;
    qfacts
        .proven_call_prefixes
        .contains(&span)
        .then(|| qfacts.calls.get(&span))
        .flatten()
}

pub(in super::super) fn postgres_schema_file<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
) -> anyhow::Result<&'a crate::postgres::SqlSchemaFileFacts> {
    facts.postgres().schema(path)
}

pub(crate) fn postgres_statements<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
    profile: Option<&crate::postgres::EmbeddedSqlOptions>,
) -> anyhow::Result<&'a [crate::postgres::SqlStatementFileFacts]> {
    facts.postgres().statements(path, profile)
}

pub(crate) fn embedded_sql<'a>(
    facts: &'a CheckFactMap,
    path: &std::path::Path,
    options: &crate::postgres::EmbeddedSqlOptions,
) -> anyhow::Result<&'a crate::postgres::EmbeddedSqlFileFacts> {
    if crate::postgres::supports_non_ts_sql(path, options) {
        return facts
            .postgres()
            .non_ts_embedded
            .get(&(path.to_path_buf(), options.clone()))
            .map(std::sync::Arc::as_ref)
            .ok_or_else(|| {
                anyhow::anyhow!("prepared embedded SQL is missing for {}", path.display())
            });
    }
    let file = facts
        .ts
        .get(path)
        .ok_or_else(|| anyhow::anyhow!("prepared facts are missing for {}", path.display()))?;
    file.postgres()
        .embedded_sql
        .iter()
        .find_map(|(key, efacts)| (key.as_ref() == options).then_some(efacts.as_ref()))
        .ok_or_else(|| {
            file.parse_error.as_ref().map_or_else(
                || anyhow::anyhow!("prepared embedded SQL projection is missing"),
                |error| anyhow::anyhow!(error.clone()),
            )
        })
}
