use crate::types::SqlSchemaFileFacts;

#[derive(Clone, Copy, Default)]
pub(super) struct ExtractOptions<'a> {
    pub(super) procedural_body: bool,
    pub(super) trigger: super::TriggerSource<'a>,
    pub(super) collect_schema_events: bool,
}

impl ExtractOptions<'_> {
    pub(super) fn with_schema_events() -> Self {
        Self {
            collect_schema_events: true,
            ..Self::default()
        }
    }
}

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
    opts: super::ExtractOptions<'_>,
) -> SqlSchemaFileFacts {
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
    let mut facts = super::extract_parsed_migration_facts(
        sql,
        &statements,
        &unanalyzable_statements,
        &tokens,
        Some(&locations),
        opts,
    );
    facts.function_calls.extend_from_slice(&functions);
    facts
}

#[doc(hidden)]
pub fn extract_from_parsed_with_failures(
    sql: &str,
    statements: &[sqlparser::ast::Statement],
    functions: &[crate::SqlFunctionCallFact],
    failures: &[crate::types::SqlUnanalyzableStatement],
    tokens: &[&[sqlparser::tokenizer::TokenWithSpan]],
    statement_locations: Option<&[sqlparser::tokenizer::Location]>,
    collect_schema_events: bool,
) -> SqlSchemaFileFacts {
    let opts = ExtractOptions {
        collect_schema_events,
        ..Default::default()
    };
    let mut facts = super::extract_parsed_migration_facts(
        sql,
        statements,
        failures,
        tokens,
        statement_locations,
        opts,
    );
    facts.function_calls.extend_from_slice(functions);
    facts
}
