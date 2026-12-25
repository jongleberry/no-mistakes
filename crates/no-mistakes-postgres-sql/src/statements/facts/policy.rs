use super::{PreparedSql, SqlStatementFileFacts, StatementPolicySources};
use sqlparser::ast::Statement;

pub(super) fn plan_queries(
    prepared: &PreparedSql<'_>,
    statements: &[Statement],
    sources: &super::StatementSources<'_>,
) -> Vec<crate::statement_facts::SqlPlanQuery> {
    use crate::migration::statements::query_complexity;
    if !sources.policy.collect_plan_queries {
        return Vec::new();
    }
    statements
        .iter()
        .enumerate()
        .filter(|(i, _)| sources.statement_is_complete(*i))
        .filter_map(|(i, statement)| {
            let locations = sources.policy.statement_locations?;
            let start = locations.get(i)?;
            let statement_tokens = prepared.plan_statement(*start);
            let mut query =
                query_complexity::extract(start.line as usize, statement, statement_tokens, &[])?;
            let tokens = prepared.tokens();
            // Rewritten token streams do not prove where a block comment sat.
            let marker_unproven = !prepared.tokens_preserve_source_positions() || tokens.is_empty();
            if marker_unproven {
                query.plan_scenario = None;
            } else if query.plan_scenario.is_none() {
                query.plan_scenario = query_complexity::embedded_plan_scenario(tokens, *start);
            }
            Some(crate::statement_facts::SqlPlanQuery {
                query,
                column: start.column as usize,
                key: crate::statement_facts::PlanStatementKey::statement(statement_tokens),
                marker_unproven,
            })
        })
        .collect()
}

pub(super) fn apply(
    sql: &str,
    prepared_sql: &PreparedSql<'_>,
    statements: &[Statement],
    policy: StatementPolicySources<'_>,
    out: &mut SqlStatementFileFacts,
) {
    let (statement_kinds, setting_uses, clause_uses, mut function_calls) =
        policy.schema.map_or_else(
            || {
                let tokens: Vec<_> = statements
                    .iter()
                    .enumerate()
                    .map(|(index, _)| {
                        policy
                            .tokens
                            .and_then(|sources| sources.get(index))
                            .and_then(Option::as_deref)
                            .unwrap_or_else(|| prepared_sql.tokens())
                    })
                    .collect();
                let facts = crate::migration::policy_facts_with_locations(
                    sql,
                    statements,
                    &tokens,
                    policy.statement_locations,
                    policy.synthetic_fragment_where,
                );
                (
                    facts.statement_kinds,
                    facts.setting_uses,
                    facts.clause_uses,
                    facts.function_calls,
                )
            },
            |facts| {
                (
                    facts.statement_kinds.clone(),
                    facts.setting_uses.clone(),
                    facts.clause_uses.clone(),
                    facts.function_calls.clone(),
                )
            },
        );
    if policy.schema.is_none() {
        function_calls.extend_from_slice(policy.functions);
        function_calls.extend_from_slice(&prepared_sql.functions());
    }
    out.statement_kinds = statement_kinds;
    out.setting_uses = setting_uses;
    out.clause_uses = clause_uses;
    out.function_calls = function_calls;
    super::dynamic_execute::project(sql, prepared_sql, out);
}

pub(super) fn table_keyword(token: &sqlparser::tokenizer::TokenWithSpan) -> bool {
    matches!(&token.token, sqlparser::tokenizer::Token::Word(word) if word.keyword == sqlparser::keywords::Keyword::TABLE)
}

pub(super) fn arbiters(
    prepared: &PreparedSql<'_>,
) -> crate::fx::FxHashMap<sqlparser::tokenizer::Location, crate::SqlConflictArbiter> {
    prepared
        .policy_arbiters()
        .iter()
        .map(|arbiter| {
            (
                arbiter.insert_start,
                super::super::conflict::expression_arbiter(arbiter),
            )
        })
        .collect()
}
