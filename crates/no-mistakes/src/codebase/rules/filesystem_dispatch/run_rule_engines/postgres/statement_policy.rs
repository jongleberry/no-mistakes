use super::{prepared_schema, rules, Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf};
use super::{Result, RuleFinding, SourceStore};

pub(super) type Scope<'a> = rules::postgres_sql_statement_policy::manifest::Scope<'a>;

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    scope: Scope<'_>,
) -> Result<Vec<RuleFinding>> {
    if scope.is_none() {
        return prepared_schema::sql_statement_policy(root, config, files, sources, facts);
    }
    match facts {
        Some(facts) => rules::postgres_sql_statement_policy::check_in_scope(
            root, config, files, sources, facts, scope,
        ),
        None => rules::postgres_sql_statement_policy::prepare_and_check(
            root, config, files, sources, scope,
        ),
    }
}
