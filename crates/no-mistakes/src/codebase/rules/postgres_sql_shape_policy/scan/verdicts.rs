use super::super::EvaluatePolicy;
use super::super::{
    verdicts::{enabled_shapes, judge},
    CompiledOptions,
};
use super::RULE_ID;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{record_sql_policy_verdicts, EmbeddedSqlFileFacts, SchemaCatalog};
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &EmbeddedSqlFileFacts,
    facts: &dyn SqlFactContext,
    catalog: Option<&SchemaCatalog>,
) -> anyhow::Result<()> {
    let prepared = facts.prepared();
    let checks = enabled_shapes(&opts.shapes);
    record_sql_policy_verdicts(
        crate::codebase::postgres::SqlPolicyVerdictContext {
            facts,
            embedded,
            statements: prepared.postgres_statements(&embedded.path, Some(&opts.embedded))?,
        },
        RULE_ID,
        &relative_slash_path(root, &embedded.path),
        &opts.embedded,
        &checks,
        opts.advise_unanalyzable,
        |check, _, statement| judge(check, statement, &opts.evaluator(), catalog),
    );
    Ok(())
}
