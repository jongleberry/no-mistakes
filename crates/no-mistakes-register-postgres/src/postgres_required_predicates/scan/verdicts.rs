use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::{
    record_sql_policy_verdicts, EmbeddedSqlFileFacts, SchemaCatalog,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::required_predicates::{CompiledOptions, Obligations};
use std::path::Path;
pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: Option<&SchemaCatalog>,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<()> {
    let obligations = Obligations::new(opts);
    let checks = obligations.checks();
    for file in embedded {
        record_sql_policy_verdicts(
            no_mistakes_core::codebase::postgres::SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: facts.postgres_statements(&file.path, Some(&opts.embedded))?,
            },
            super::super::RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| obligations.judge(check, statement, catalog),
        );
    }
    Ok(())
}
