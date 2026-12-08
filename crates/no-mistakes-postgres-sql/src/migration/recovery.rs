use crate::types::SqlSchemaFileFacts;

pub fn recovery_failures(
    parsed: &[super::super::parse::LocatedStatement],
) -> Vec<super::super::types::SqlUnanalyzableStatement> {
    let mut failures: Vec<_> = parsed
        .iter()
        .filter_map(|item| item.recovery_failure.clone())
        .collect();
    failures.sort_by_key(|failure| (failure.line, failure.column));
    failures
}

pub(super) fn extract_located_migration_facts(
    sql: &str,
    parsed: Vec<crate::parse::LocatedStatement>,
    procedural_body: bool,
    trigger: super::TriggerSource<'_>,
) -> SqlSchemaFileFacts {
    extract_located_migration_facts_with_ops(sql, parsed, procedural_body, trigger).0
}

pub(super) fn extract_located_migration_facts_with_ops(
    sql: &str,
    parsed: Vec<crate::parse::LocatedStatement>,
    procedural_body: bool,
    trigger: super::TriggerSource<'_>,
) -> (SqlSchemaFileFacts, Vec<super::table_events::SearchPathOp>) {
    let unanalyzable_statements = recovery_failures(&parsed);
    let (located, functions) = crate::parse::partition_function_sources(parsed);
    let sources: Vec<_> = located
        .iter()
        .map(|item| item.source.clone().or_else(|| item.chunk_tokens.clone()))
        .collect();
    let tokens: Vec<_> = sources
        .iter()
        .map(|source| source.as_deref().unwrap_or_default())
        .collect();
    let locations: Vec<_> = located
        .iter()
        .map(crate::parse::LocatedStatement::policy_start)
        .collect();
    let statements: Vec<_> = located.into_iter().map(|item| item.statement).collect();
    let (mut facts, ops) = super::extract_parsed_migration_facts(
        sql,
        &statements,
        &unanalyzable_statements,
        &tokens,
        Some(&locations),
        procedural_body,
        trigger,
    );
    facts.function_calls.extend_from_slice(&functions);
    (facts, ops)
}
