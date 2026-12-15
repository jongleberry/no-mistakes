use crate::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_rules::native_sql_advice::AdvisorySink;
pub(super) use no_mistakes_postgres_rules::native_sql_advice::{
    record_parse_failures, NativeSqlAdvice, NativeSqlAdviceCache,
};

impl AdvisorySink for dyn SqlFactContext + '_ {
    fn record_sql_advisory(&self, verdict: crate::codebase::postgres::SqlObligationVerdict) {
        SqlFactContext::record_sql_advisory(self, verdict);
    }
}
