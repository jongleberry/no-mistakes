use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_engine::{
    EmbeddedSqlOptions, SqlObligationVerdict, SqlStatementFileFacts,
};
use no_mistakes_postgres_rules::native_sql_advice::AdvisorySink;
pub(crate) use no_mistakes_postgres_rules::native_sql_advice::{
    NativeSqlAdvice, NativeSqlAdviceCache,
};

pub(crate) struct CoreAdvisorySink<'a>(pub(crate) &'a dyn SqlFactContext);

impl AdvisorySink for CoreAdvisorySink<'_> {
    fn record_sql_advisory(&self, verdict: SqlObligationVerdict) {
        self.0.record_sql_advisory(verdict);
    }
}

pub(crate) fn record_parse_failures(
    facts: &dyn SqlFactContext,
    rule: &str,
    profile: &EmbeddedSqlOptions,
    file: &str,
    source: &str,
    statements: &SqlStatementFileFacts,
) {
    no_mistakes_postgres_rules::native_sql_advice::record_parse_failures(
        &CoreAdvisorySink(facts),
        rule,
        profile,
        file,
        source,
        statements,
    );
}
