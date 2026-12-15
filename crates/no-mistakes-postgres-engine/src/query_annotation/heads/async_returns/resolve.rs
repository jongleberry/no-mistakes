//! Exactly caller -> async factory -> direct prepared append-effect exports.
use crate::query_annotation::heads::host::{source_failed, FailedSqlSources, HeadHost};
use std::path::{Path, PathBuf};

pub fn project(
    files: &mut impl HeadHost,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Vec<(PathBuf, super::Span, FailedSqlSources)> {
    let mut completed = Vec::new();
    let mut effect_resolver = super::super::effects::Resolver::new(files, resolve);
    let mut failed = Vec::new();
    for (path, file) in files.iter() {
        let Some(heads) = file.heads else {
            continue;
        };
        for pending in &heads.pending_async_returns {
            let Some(target) = resolve(&pending.specifier, path) else {
                continue;
            };
            if source_failed(files, &target) {
                failed.push((path.clone(), pending.span, [target].into_iter().collect()));
                continue;
            }
            let Some(summary) = files
                .get(&target)
                .and_then(|file| file.heads)
                .and_then(|heads| heads.exported_async_returns.get(&pending.imported))
            else {
                continue;
            };
            let mut effect_failures = FailedSqlSources::new();
            let proven = summary.required.iter().all(|effect| {
                let (proven, failed) = effect_resolver.project(&target, effect);
                effect_failures.extend(failed);
                proven
            });
            if !effect_failures.is_empty() {
                failed.push((path.clone(), pending.span, effect_failures));
            }
            if proven {
                completed.push((path.clone(), pending.span, summary.proof));
            }
        }
    }
    drop(effect_resolver);
    for (path, span, proof) in completed {
        let Some(heads) = files.heads_mut(&path) else {
            continue;
        };
        if let Some(call) = heads.calls.get_mut(&span) {
            *call = proof;
        }
    }
    failed
}
