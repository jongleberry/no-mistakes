use super::ProjectedCalls;
use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{
    sql_source_prerequisites::{SqlProjection, SqlSourceKey},
    CheckFileFacts,
};
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::FxHashMap;

use no_mistakes_postgres_engine::query_annotation::project::merge::{CallUpdate, Projection};
use std::path::PathBuf;

pub(super) fn apply(
    files: &mut FileIdMap<CheckFileFacts>,
    originals: &FxHashMap<PathBuf, PathBuf>,
    options: &EmbeddedSqlOptions,
    mut projection: Projection,
    projected: &mut ProjectedCalls,
) {
    let key = SqlSourceKey::profile(SqlProjection::AnnotationMax, options);
    for (path, failures) in projection.failures {
        files
            .get_mut(&originals[&path])
            .expect("prepared evaluation root")
            .sql_source_prerequisites
            .record(&key, (0, 0), failures);
    }
    for ((path, span), failures) in projection.fact_failures {
        files
            .get_mut(&originals[&path])
            .expect("prepared event source")
            .sql_source_prerequisites
            .record(&key, span, failures);
    }
    for CallUpdate {
        path,
        span,
        value,
        proven_prefix,
    } in projection.calls
    {
        let file = files
            .get_mut(&originals[&path])
            .expect("projected source remains in the prepared map");
        let (_, facts) = file
            .postgres_mut()
            .query_annotation
            .iter_mut()
            .find(|(profile, _)| profile == options)
            .expect("projected annotation profile remains prepared");
        facts.calls.insert(span, value);
        if proven_prefix {
            facts.proven_call_prefixes.insert(span);
        } else {
            facts.proven_call_prefixes.remove(&span);
        }
    }
    // Later profiles replace earlier values for the same projected call.
    projected.append(&mut projection.executed);
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
