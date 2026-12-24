use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::constraint_validate::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_sql_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_simple_schema_rule(
        root,
        config,
        all_files,
        sources,
        facts,
        RULE_ID,
        |root, files| {
            let histories = facts.migration_histories();
            no_mistakes_postgres_rules::constraint_validate::evaluate(root, files, histories)
        },
    )
}
