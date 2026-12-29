use super::super::view_bounds::ViewBounds;
use super::{CompiledOptions, RULE_ID};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::{
    record_sql_policy_verdicts, EmbeddedSqlFileFacts, SchemaCatalog, SqlPolicyVerdictContext,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::bounded_statements::verdict::{judge_statement, verdict_checks};
use std::path::Path;

pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<()> {
    let prepared = facts.prepared();
    let checks = verdict_checks(opts);
    for file in embedded {
        record_sql_policy_verdicts(
            SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: prepared.postgres_statements(&file.path, Some(&opts.embedded))?,
            },
            RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| judge_statement(check, statement, opts, catalog, views),
        );
    }
    Ok(())
}
