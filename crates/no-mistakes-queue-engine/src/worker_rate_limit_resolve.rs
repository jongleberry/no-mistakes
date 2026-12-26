use crate::extract::FileFacts;
use crate::extract_model::WorkerRateLimitTarget;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "worker_rate_limit_resolve_follow.rs"]
mod follow;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ResolveMode {
    Instance,
    Constructor,
    CallReturn,
}

pub(super) enum ResolvedExport {
    Worker(PathBuf, Option<usize>),
    QueueUnresolved,
    NonWorker,
}

#[derive(Clone, Copy, Default)]
pub(super) struct FollowState {
    pub(super) seen_queue: bool,
    pub(super) from_class_base: bool,
}

pub(super) struct ResolveCtx<'a, R> {
    pub(super) facts: &'a HashMap<PathBuf, FileFacts>,
    pub(super) resolver: &'a R,
    pub(super) remapper: &'a dyn crate::PathRemapper,
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let ctx = ResolveCtx {
        facts,
        resolver,
        remapper,
    };
    let mut updates: Vec<(PathBuf, usize, Option<WorkerRateLimitTarget>)> = Vec::new();
    for (path, file) in facts.iter() {
        for (index, site) in file.worker_rate_limits.iter().enumerate() {
            let target_path = match &site.target {
                WorkerRateLimitTarget::Imported { local } => {
                    ctx.resolve_imported(path, file, local, ResolveMode::Instance, site.mutated)
                }
                WorkerRateLimitTarget::Namespace { source, exported } => {
                    ctx.resolve_export(path, source, exported, ResolveMode::Instance, site.mutated)
                }
                WorkerRateLimitTarget::ConstructedImported { local } => {
                    ctx.resolve_imported(path, file, local, ResolveMode::Constructor, site.mutated)
                }
                WorkerRateLimitTarget::ConstructedNamespace { source, exported } => ctx
                    .resolve_export(
                        path,
                        source,
                        exported,
                        ResolveMode::Constructor,
                        site.mutated,
                    ),
                WorkerRateLimitTarget::CallImported { local } => {
                    ctx.resolve_imported(path, file, local, ResolveMode::CallReturn, site.mutated)
                }
                WorkerRateLimitTarget::CallNamespace { source, exported } => ctx.resolve_export(
                    path,
                    source,
                    exported,
                    ResolveMode::CallReturn,
                    site.mutated,
                ),
                _ => continue,
            };
            updates.push((path.clone(), index, target_path));
        }
    }
    for (path, index, target_path) in updates.into_iter().rev() {
        let file = facts.get_mut(&path).expect("path came from facts");
        match target_path {
            Some(target) => file.worker_rate_limits[index].target = target,
            None => {
                file.worker_rate_limits.remove(index);
            }
        }
    }
}

impl<R: ImportResolverFacade> ResolveCtx<'_, R> {
    fn resolve_imported(
        &self,
        path: &Path,
        file: &FileFacts,
        local: &str,
        mode: ResolveMode,
        mutated: bool,
    ) -> Option<WorkerRateLimitTarget> {
        let binding = file.imports.iter().find(|imp| imp.local == local)?;
        self.resolve_export(path, &binding.source, &binding.imported, mode, mutated)
    }

    fn resolve_export(
        &self,
        path: &Path,
        specifier: &str,
        exported: &str,
        mode: ResolveMode,
        mutated: bool,
    ) -> Option<WorkerRateLimitTarget> {
        let mut visited = HashSet::new();
        match self.follow_source(
            path,
            specifier,
            exported,
            mode,
            FollowState::default(),
            &mut visited,
        ) {
            ResolvedExport::Worker(file, worker_index) if !mutated => {
                Some(WorkerRateLimitTarget::ResolvedWorker { file, worker_index })
            }
            ResolvedExport::Worker(..) | ResolvedExport::QueueUnresolved => {
                Some(WorkerRateLimitTarget::Unresolved)
            }
            ResolvedExport::NonWorker => None,
        }
    }
}
