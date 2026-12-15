use super::{SqlFactSite, SqlStatementFileFacts};

pub(super) fn policy_lines(
    facts: &mut SqlStatementFileFacts,
    line: &impl Fn(SqlFactSite, usize, usize) -> usize,
) {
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
