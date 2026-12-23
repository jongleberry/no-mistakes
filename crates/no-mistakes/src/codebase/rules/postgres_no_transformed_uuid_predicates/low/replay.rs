use super::cache;
use crate::codebase::postgres::sql_identifier_syntax::{
    helper_recovery::ApplicationKey, literal_projection::ProjectedLiteral, Input,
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
        let Some(calls) = file.postgres().sql_identifier_syntax.calls_for(&key) else {
            continue;
        };
        let source = application.sources.read_source_path(path)?;
        let literals = cache::literals(file, application.facts, path, &source);
        // Only what the scan looks up for each executor call.
        let unresolved = calls.iter().any(|call| {
            let literal = match &call.input {
                Input::Sql { source_span, .. } => literals.get(&(None, *source_span)),
                Input::Recovered(_) => literals.get(&(Some(key.clone()), call.span)),
                _ => None,
            };
            match literal {
                Some(ProjectedLiteral::Direct(Ok(Some(uses)))) => {
                    uses.iter().any(|use_| columns.needs_table_facts(use_))
                }
                Some(ProjectedLiteral::Recovered { alternatives }) => alternatives
                    .iter()
                    .filter_map(|(_, uses)| uses.as_ref().ok())
                    .flatten()
                    .any(|use_| columns.needs_table_facts(use_)),
                _ => false,
            }
        });
        if unresolved {
            return Ok(true);
        }
    }
    Ok(false)
}
