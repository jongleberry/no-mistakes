use super::{record_sql_policy_verdicts, SqlBranchJudgment, SqlPolicyVerdictContext};
use crate::postgres::EmbeddedSqlOptions;

#[test]
fn record_returns_when_sql_verdicts_were_not_requested() {
    let facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    record_sql_policy_verdicts(
        SqlPolicyVerdictContext {
            facts: &facts,
            embedded: &Default::default(),
            statements: &[],
        },
        "postgres-rule",
        "query.ts",
        &EmbeddedSqlOptions::default(),
        &["bound".to_string()],
        false,
        |_, _, _| SqlBranchJudgment::clear(),
    );
    assert!(facts.sql_verdicts().is_empty());
}
