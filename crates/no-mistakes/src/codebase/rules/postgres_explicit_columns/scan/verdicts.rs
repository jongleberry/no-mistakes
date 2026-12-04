use super::{CompiledOptions, SchemaCatalog, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{record_sql_policy_verdicts, EmbeddedSqlFileFacts};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::explicit_columns::judge;
use std::path::Path;

pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: &SchemaCatalog,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<()> {
    let mut checks = vec!["select-star".to_string()];
    if opts.policy.check_returning {
        checks.push("returning-star".to_string());
    }
    for file in embedded {
        record_sql_policy_verdicts(
            crate::codebase::postgres::SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: facts.postgres_statements(&file.path, Some(&opts.policy.embedded))?,
            },
            RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.policy.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| judge(check, statement, &opts.policy, catalog),
        );
    }
    Ok(())
}
