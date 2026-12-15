use super::rules::{
    postgres_catalog_counts, postgres_column_check_constraints, postgres_column_requires_trigger,
    postgres_conflict_ordering, postgres_duplicate_function_body, postgres_lock_ordering,
    postgres_materialized_view_shape, postgres_polymorphic_target, postgres_relational_storage,
    postgres_required_comments, POSTGRES_CATALOG_COUNTS, POSTGRES_COLUMN_CHECK_CONSTRAINTS,
    POSTGRES_COLUMN_REQUIRES_TRIGGER, POSTGRES_CONFLICT_ORDERING, POSTGRES_DUPLICATE_FUNCTION_BODY,
    POSTGRES_LOCK_ORDERING, POSTGRES_MATERIALIZED_VIEW_SHAPE, POSTGRES_POLYMORPHIC_TARGET,
    POSTGRES_RELATIONAL_STORAGE, POSTGRES_REQUIRED_COMMENTS,
};
use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore};

pub(super) fn duplicate_function_body(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_duplicate_function_body::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_duplicate_function_body::check_with_files_and_sources(
            root, config, files, sources,
        ),
    }
}

pub(super) fn required_comments(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_required_comments::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => {
            postgres_required_comments::check_with_files_and_sources(root, config, files, sources)
        }
    }
}

pub(super) fn column_check_constraints(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_column_check_constraints::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_column_check_constraints::check_with_files_and_sources(
            root, config, files, sources,
        ),
    }
}

pub(super) fn column_requires_trigger(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_column_requires_trigger::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_column_requires_trigger::check_with_files_and_sources(
            root, config, files, sources,
        ),
    }
}

pub(super) fn conflict_ordering(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_conflict_ordering::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => {
            postgres_conflict_ordering::check_with_files_and_sources(root, config, files, sources)
        }
    }
}

pub(super) fn lock_ordering(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_lock_ordering::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_lock_ordering::check_with_files_and_sources(root, config, files, sources),
    }
}

pub(super) fn materialized_view_shape(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_materialized_view_shape::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => postgres_materialized_view_shape::check_with_files_and_sources(
            root, config, files, sources,
        ),
    }
}

pub(super) fn relational_storage(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_relational_storage::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => {
            postgres_relational_storage::check_with_files_and_sources(root, config, files, sources)
        }
    }
}

pub(super) fn polymorphic_target(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    match facts {
        Some(facts) => postgres_polymorphic_target::check_with_files_sources_and_facts(
            root, config, files, sources, facts,
        ),
        None => {
            postgres_polymorphic_target::check_with_files_and_sources(root, config, files, sources)
        }
    }
}

pub(super) fn run(
    rule_id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Option<Result<Vec<RuleFinding>>> {
    Some(match rule_id {
        POSTGRES_DUPLICATE_FUNCTION_BODY => {
            duplicate_function_body(root, config, files, sources, facts)
        }
        POSTGRES_COLUMN_CHECK_CONSTRAINTS => {
            column_check_constraints(root, config, files, sources, facts)
        }
        POSTGRES_POLYMORPHIC_TARGET => polymorphic_target(root, config, files, sources, facts),
        POSTGRES_RELATIONAL_STORAGE => relational_storage(root, config, files, sources, facts),
        POSTGRES_CATALOG_COUNTS => match facts {
            Some(facts) => postgres_catalog_counts::check_with_files_sources_and_facts(
                root, config, files, sources, facts,
            ),
            None => {
                postgres_catalog_counts::check_with_files_and_sources(root, config, files, sources)
            }
        },
        POSTGRES_REQUIRED_COMMENTS => required_comments(root, config, files, sources, facts),
        POSTGRES_MATERIALIZED_VIEW_SHAPE => {
            materialized_view_shape(root, config, files, sources, facts)
        }
        POSTGRES_COLUMN_REQUIRES_TRIGGER => {
            column_requires_trigger(root, config, files, sources, facts)
        }
        POSTGRES_CONFLICT_ORDERING => conflict_ordering(root, config, files, sources, facts),
        POSTGRES_LOCK_ORDERING => lock_ordering(root, config, files, sources, facts),
        _ => return None,
    })
}
