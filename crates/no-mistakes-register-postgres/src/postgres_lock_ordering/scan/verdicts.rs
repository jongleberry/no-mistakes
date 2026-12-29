use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::{
    combine_sql_verdicts, sql_evidence_for_call, EmbeddedSqlFileFacts, SchemaCatalog,
    SqlStatementFileFacts,
};
use no_mistakes_postgres_rules::lock_ordering::CompiledOptions;
use no_mistakes_postgres_rules::lock_reason::SourceWaiver;

pub(super) fn record(
    file: &str,
    waivers: &[SourceWaiver],
    embedded: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    statements: Option<&[SqlStatementFileFacts]>,
    facts: &dyn SqlFactContext,
) {
    let prepared = statements
        .map(no_mistakes_core::codebase::rules::index_sql_variants)
        .unwrap_or_default();
    no_mistakes_postgres_rules::lock_ordering::verdicts::record(
        (file, waivers),
        embedded,
        opts,
        catalog,
        |call, index| prepared.get(&(call, index)).copied(),
        no_mistakes_postgres_rules::lock_ordering::verdicts::VerdictPolicy {
            combine: combine_sql_verdicts,
            evidence: sql_evidence_for_call,
        },
        |verdict| facts.record_sql_verdict(verdict),
    );
}
