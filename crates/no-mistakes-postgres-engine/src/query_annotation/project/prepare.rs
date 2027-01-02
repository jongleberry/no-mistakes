use super::super::{
    modules::{Module, ModuleFacts},
    QueryAnnotationFileFacts,
};
use super::{demand, FailedSqlSources, File, Profile};
use crate::{fx::FxHashMap, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_rule_kernel::diagnostics;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct Input<'a, T> {
    pub ts: &'a Arc<T>,
    pub failed: bool,
    pub parse_error: bool,
    pub query_annotation: &'a [(EmbeddedSqlOptions, QueryAnnotationFileFacts)],
    pub embedded_sql: &'a [(Arc<EmbeddedSqlOptions>, Arc<EmbeddedSqlFileFacts>)],
}
pub trait ProfileHost {
    type Facts: ModuleFacts + 'static;
    fn files(&self) -> impl Iterator<Item = (&PathBuf, Input<'_, Self::Facts>)>;
    fn failed_sources(&self, failed: &[&PathBuf], options: &EmbeddedSqlOptions)
        -> FailedSqlSources;
}
fn trace<T>(label: &str, f: impl FnOnce() -> T) -> T {
    match diagnostics::current() {
        Some(observer) if observer.detailed() => {
            observer.trace(label, diagnostics::current_timing_kind(), f)
        }
        _ => f(),
    }
}
pub fn profiles<'a>(
    files: &'a impl ProfileHost,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Vec<Profile<'a>> {
    let failed_files = files
        .files()
        .filter(|(_, file)| file.failed)
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    let empty_failures = Arc::<FailedSqlSources>::default();
    let mut profiles = files
        .files()
        .flat_map(|(_, file)| {
            file.query_annotation
                .iter()
                .map(|(options, _)| options.clone())
        })
        .collect::<Vec<_>>();
    profiles.sort();
    profiles.dedup();
    let observer = diagnostics::current();
    let module_ids = Arc::new(super::super::module_ids::ModuleIds::new(
        files
            .files()
            .filter(|(_, file)| !file.parse_error && !file.query_annotation.is_empty())
            .map(|(path, _)| normalize_path(path)),
    ));
    if let Some(observer) = &observer {
        observer.increment("postgres.annotation.profiles", profiles.len() as u64);
    }
    let modules = trace("postgres.annotation.prepare.modules", || {
        files
            .files()
            .filter(|(_, file)| !file.parse_error && !file.query_annotation.is_empty())
            .map(|(path, file)| {
                (
                    path.clone(),
                    Arc::new(
                        Module::new(Arc::clone(file.ts)).with_module_ids(Arc::clone(&module_ids)),
                    ),
                )
            })
            .collect::<FxHashMap<_, _>>()
    });
    profiles
        .into_iter()
        .map(|options| {
            let failed_sources = if failed_files.is_empty() {
                Arc::clone(&empty_failures)
            } else {
                Arc::new(files.failed_sources(&failed_files, &options))
            };
            let collected = files
                .files()
                .filter_map(|(path, file)| {
                    if file.parse_error {
                        return None;
                    }
                    let (_, facts) = file
                        .query_annotation
                        .iter()
                        .find(|(profile, _)| profile == &options)?;
                    let (_, embedded) = file
                        .embedded_sql
                        .iter()
                        .find(|(profile, _)| profile.as_ref() == &options)
                        .expect("annotation summaries borrow their embedded profile");
                    Some((
                        normalize_path(path),
                        File {
                            module: Arc::clone(&modules[path]),
                            facts,
                            // A literal prefix cannot prove an executor's identity.
                            executors: embedded
                                .call_spans
                                .iter()
                                .zip(&embedded.calls)
                                .filter(|(_, call)| {
                                    call.unproven_receiver_evidence
                                        .as_ref()
                                        .is_none_or(|e| !e.ambiguous_export)
                                })
                                .map(|(span, _)| *span)
                                .collect(),
                        },
                    ))
                })
                .collect::<FxHashMap<_, _>>();
            let untrusted_array_intrinsics = collected
                .values()
                .any(|file| file.facts.array_prototype_exposed);
            let roots = trace("postgres.annotation.prepare.roots", || {
                demand::roots(&collected, resolve)
            });
            if let Some(observer) = &observer {
                observer.increment("postgres.annotation.roots", roots.len() as u64);
                super::work::roots(observer, &collected, &roots, resolve);
            }

            let roots = roots.into_iter().map(Path::to_path_buf).collect();
            Profile {
                options,
                files: collected,
                roots,
                untrusted_array_intrinsics,
                failed_sources,
            }
        })
        .collect()
}
