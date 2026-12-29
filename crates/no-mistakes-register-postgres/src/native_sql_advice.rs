use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_engine::SqlObligationVerdict;
use no_mistakes_postgres_rules::native_sql_advice::AdvisorySink;
pub(crate) use no_mistakes_postgres_rules::native_sql_advice::NativeSqlAdvice;

pub(crate) struct CoreAdvisorySink<'a>(pub(crate) &'a dyn SqlFactContext);

impl AdvisorySink for CoreAdvisorySink<'_> {
    fn record_sql_advisory(&self, verdict: SqlObligationVerdict) {
        self.0.record_sql_advisory(verdict);
    }
}
