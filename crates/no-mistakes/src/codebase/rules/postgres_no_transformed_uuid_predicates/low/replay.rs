use super::cache;
use crate::codebase::postgres::sql_identifier_syntax::{
    helper_recovery::ApplicationKey, literal_projection::ProjectedLiteral,
};
use crate::codebase::rules::empty_replay::Application;
use crate::codebase::rules::postgres_no_transformed_uuid_predicates::evaluate::Columns;
use crate::codebase::rules::postgres_no_transformed_uuid_predicates::{CompiledOptions, RULE_ID};
use std::path::PathBuf;

/// Whether a literal passed to an executor transforms a column with no known owner.
pub(in crate::codebase::rules::postgres_no_transformed_uuid_predicates) fn unresolved_literals(
    application: &Application<'_>,
    opts: &CompiledOptions,
    files: &[PathBuf],
    index: usize,
    columns: &Columns<'_>,
) -> anyhow::Result<bool> {
    let key = ApplicationKey::new(&opts.embedded, RULE_ID, index);
    for path in files {
        let Some(file) = application.facts.ts.get(path) else {
            continue;
        };
        if file.postgres().sql_identifier_syntax.calls_for(&key).is_none() {
            continue;
        }
        let source = application.sources.read_source_path(path)?;
        let unresolved = cache::literals(file, application.facts, path, &source)
            .iter()
            .filter(|((owner, _), _)| owner.as_ref().is_none_or(|owner| *owner == key))
            .any(|(_, literal)| match literal {
                ProjectedLiteral::Direct(Ok(Some(uses))) => {
                    uses.iter().any(|use_| columns.resolve(use_).is_err())
                }
                ProjectedLiteral::Recovered { alternatives } => alternatives
                    .iter()
                    .filter_map(|(_, uses)| uses.as_ref().ok())
                    .flatten()
                    .any(|use_| columns.resolve(use_).is_err()),
                _ => false,
            });
        if unresolved {
            return Ok(true);
        }
    }
    Ok(false)
}
