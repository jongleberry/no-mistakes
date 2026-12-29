use super::rules::{
    postgres_bounded_statements, postgres_explicit_columns, postgres_required_predicates,
    postgres_sql_statement_policy,
};
use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore};

// Both entry points use the caller's source snapshot. Prepared runs also reuse its facts.
macro_rules! file_checker {
    ($name:ident, $rule:ident) => {
        pub(super) fn $name(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
            sources: &Arc<SourceStore>,
            facts: Option<&CheckFactMap>,
        ) -> Result<Vec<RuleFinding>> {
            match facts {
                Some(facts) => {
                    $rule::check_with_files_sources_and_facts(root, config, files, sources, facts)
                }
                None => $rule::check_with_files_and_sources(root, config, files, sources),
            }
        }
    };
}
pub(super) use file_checker;

file_checker!(sql_statement_policy, postgres_sql_statement_policy);
file_checker!(bounded_statements, postgres_bounded_statements);
file_checker!(explicit_columns, postgres_explicit_columns);
file_checker!(required_predicates, postgres_required_predicates);
