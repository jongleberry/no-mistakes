use super::{prepared_schema, rules, Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf};
use super::{Result, RuleFinding, SourceStore};
use crate::codebase::analysis_session::AnalysisSession;

/// The request session and its repository-wide path inventory, when prepared.
pub(super) type Scope<'a> = Option<(&'a AnalysisSession, &'a [PathBuf])>;

/// Manifest imports resolve against the request's inventory, not the rule's
/// project-scoped candidate list.
pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    scope: Scope<'_>,
) -> Result<Vec<RuleFinding>> {
    match (facts, scope) {
        (Some(facts), Some((session, visible))) => {
            rules::postgres_sql_statement_policy::check_with_files_sources_facts_and_visibility(
                root, config, files, sources, facts, visible, session,
            )
        }
        _ => prepared_schema::sql_statement_policy(root, config, files, sources, facts),
    }
}
