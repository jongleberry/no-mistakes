use super::rules::{
    postgres_conflict_ordering, postgres_lock_ordering, POSTGRES_CONFLICT_ORDERING,
    POSTGRES_LOCK_ORDERING,
};
use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore};

use super::prepared_schema::file_checker;

file_checker!(conflict_ordering, postgres_conflict_ordering);
file_checker!(lock_ordering, postgres_lock_ordering);

pub(super) fn run(
    rule_id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Option<Result<Vec<RuleFinding>>> {
    Some(match rule_id {
        POSTGRES_CONFLICT_ORDERING => conflict_ordering(root, config, files, sources, facts),
        POSTGRES_LOCK_ORDERING => lock_ordering(root, config, files, sources, facts),
        _ => return None,
    })
}
