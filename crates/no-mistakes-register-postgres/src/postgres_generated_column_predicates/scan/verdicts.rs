use super::{CompiledOptions, Evaluation, RULE_ID};
use no_mistakes_core::codebase::check_facts::{PathMembership, SqlFactContext};
use no_mistakes_core::codebase::postgres::{record_sql_policy_verdicts, EmbeddedSqlFileFacts};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    queries: &PathMembership<'_>,
    evaluation: &Evaluation,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<()> {
    let prepared = facts.prepared();
    let checks = evaluation.checks();
    for file in embedded.iter().filter(|file| queries.contains(&file.path)) {
        record_sql_policy_verdicts(
            no_mistakes_core::codebase::postgres::SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: prepared.postgres_statements(&file.path, Some(&opts.embedded))?,
            },
            RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| evaluation.judge(check, statement),
        );
    }
    Ok(())
}
