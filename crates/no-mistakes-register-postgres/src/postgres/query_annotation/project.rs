use no_mistakes_postgres_engine::query_annotation::project::{parallel, ProjectedCalls};
#[cfg(test)]
mod demand;
mod merge;
mod prepare;

use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::FxHashMap;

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
        let host = prepare::Profiles(files);
        let profiles = no_mistakes_core::perf_trace::trace("postgres.annotation.prepare", || {
            prepare::profiles(&host, &resolve)
        });
        no_mistakes_core::perf_trace::trace("postgres.annotation.evaluate", || {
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

#[cfg(test)]
mod demand_parity_tests;
#[cfg(test)]
mod demand_roots_tests;
#[cfg(test)]
mod event_prerequisites_tests;
#[cfg(test)]
mod imported_prefixes_tests;
#[cfg(test)]
mod profile_lifetimes_tests;
#[cfg(test)]
mod root_scheduling_tests;
#[cfg(test)]
mod source_prerequisites_tests;
#[cfg(test)]
mod target_reuse_tests;
#[cfg(test)]
mod tests;
