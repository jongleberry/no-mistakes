use super::{SqlFactSite, SqlStatementFileFacts};

pub(super) fn policy_lines(
    facts: &mut SqlStatementFileFacts,
    line: &impl Fn(SqlFactSite, usize, usize) -> usize,
) {
    for (i, query) in facts.resolved_queries.iter_mut().enumerate() {
        if let Some(span) = query
            .scopes
            .first_mut()
            .and_then(|scope| scope.span.as_mut())
        {
            span.start.line = line(
                SqlFactSite::ResolvedQuery(i),
                span.start.line,
                span.start.column,
            );
        }
        for relation in &mut query.relations {
            if let Some(span) = &mut relation.span {
                span.start.line = line(
                    SqlFactSite::QueryRelation(i, relation.id),
                    span.start.line,
                    span.start.column,
                );
            }
        }
    }
    for (i, failure) in facts.parse_failures.iter_mut().enumerate() {
        failure.line = line(SqlFactSite::ParseFailure(i), failure.line, failure.column);
    }
    for (i, plan) in facts.plan_queries.iter_mut().enumerate() {
        plan.query.line = line(SqlFactSite::PlanQuery(i), plan.query.line, plan.column);
    }
    for (i, setting) in facts.setting_uses.iter_mut().enumerate() {
        setting.line = line(SqlFactSite::Setting(i), setting.line, 1);
    }
    for (i, clause) in facts.clause_uses.iter_mut().enumerate() {
        clause.line = line(SqlFactSite::Clause(i), clause.line, clause.column);
    }
    for (i, function) in facts.function_calls.iter_mut().enumerate() {
        function.line = line(SqlFactSite::Function(i), function.line, function.column);
    }
    for (i, statement) in facts.statement_kinds.iter_mut().enumerate() {
        statement.line = line(SqlFactSite::StatementKind(i), statement.line, 1);
    }
}

pub(super) fn rebase_dynamic_execute(
    facts: &mut SqlStatementFileFacts,
    source_line: &impl Fn(usize, usize) -> usize,
) {
    for insert in &mut facts.dynamic_execute_inserts {
        insert.line = source_line(insert.line, insert.column.max(1));
    }
    for trigger in &mut facts.dynamic_execute_triggers {
        trigger.line = source_line(trigger.line, trigger.column.max(1));
    }
    for failure in &mut facts.dynamic_execute_parse_failures {
        failure.line = source_line(failure.line, failure.column.max(1));
    }
}
