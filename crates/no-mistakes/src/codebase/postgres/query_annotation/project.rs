use no_mistakes_postgres_engine::query_annotation::project::{parallel, ProjectedCalls};
#[cfg(test)]
mod demand;
mod merge;
mod prepare;

use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::FileIdMap;
use crate::fx::FxHashMap;

use std::path::{Path, PathBuf};

/// Resolve owned syntax against the request's canonical module facts and
/// resolver. No source reads or parsing occur in this projection.
pub(crate) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf> + Sync,
) {
    let _ = project_impl(files, resolve, false);
}

pub(crate) fn project_executed(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf> + Sync,
) -> ProjectedCalls {
    project_impl(files, resolve, true)
}

fn project_impl(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf> + Sync,
    collect_executed: bool,
) -> ProjectedCalls {
    let mut projected = ProjectedCalls::new();
    let originals = files
        .into_iter()
        .map(|(path, _)| (normalize_path(path), path.clone()))
        .collect::<FxHashMap<_, _>>();
    let profiles = {
        let profiles = crate::perf_trace::trace("postgres.annotation.prepare", || {
            prepare::profiles(files, &resolve)
        });
        crate::perf_trace::trace("postgres.annotation.evaluate", || {
            parallel::evaluate(profiles, &resolve, collect_executed)
        })
    };
    // Indexed profile collection preserves the historical overwrite order.
    for profile in profiles {
        merge::apply(
            files,
            &originals,
            &profile.options,
            profile.projection,
            &mut projected,
        );
    }
    projected
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod demand_parity_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod demand_roots_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod event_prerequisites_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod imported_prefixes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod profile_lifetimes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod root_scheduling_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod source_prerequisites_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod target_reuse_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
