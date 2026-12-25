use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions, SqlStatementFileFacts,
};
pub use no_mistakes_postgres_engine::verdict::{SqlBranchJudgment, SqlResidualReason};

/// Prepared inputs shared by the owning rule's per-subcheck judgments.
pub struct SqlPolicyVerdictContext<'a> {
    pub facts: &'a dyn SqlFactContext,
    pub embedded: &'a EmbeddedSqlFileFacts,
    pub statements: &'a [SqlStatementFileFacts],
}

/// Attach per-obligation proof to the same prepared call/statement projection
/// the rule already consumes. `checks` contains only enabled subchecks.
pub fn record_sql_policy_verdicts(
    context: SqlPolicyVerdictContext<'_>,
    rule: &str,
    file: &str,
    profile: &EmbeddedSqlOptions,
    checks: &[String],
    advisory: bool,
    judge: impl Fn(&str, &EmbeddedSqlCall, &SqlStatementFileFacts) -> SqlBranchJudgment,
) {
    if !context.facts.wants_sql_verdicts() {
        return;
    }
    no_mistakes_postgres_engine::verdict::record::record_sql_policy_verdicts(
        no_mistakes_postgres_engine::verdict::record::SqlPolicyVerdictContext {
            record: |verdict| context.facts.record_sql_verdict(verdict),
            embedded: context.embedded,
            statements: context.statements,
        },
        rule,
        file,
        profile,
        checks,
        advisory,
        judge,
    );
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
