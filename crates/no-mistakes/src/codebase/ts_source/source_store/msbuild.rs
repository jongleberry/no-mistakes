use super::{once_lock_slot, SourceStore};
use crate::codebase::dotnet::DotnetProjectFacts;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;

#[derive(Default)]
pub(super) struct Slots {
    evaluations: DashMap<PathBuf, Arc<OnceLock<Evaluation>>>,
    project_errors: DashMap<PathBuf, String>,
}

impl SourceStore {
    // Share the SDK result across aliases, selection and diagnostics. Errors name the project,
    // except a missing SDK. Inventory filtering, test overrides and static fallback stay caller-local.
    pub(crate) fn msbuild_project(
        &self,
        path: &Path,
        evaluate: impl FnOnce() -> Evaluation,
    ) -> Evaluation {
        self.increment("msbuild.requests", 1);
        let slots = self.msbuild.get_or_init(Slots::default);
        once_lock_slot(&slots.evaluations, path.to_path_buf())
            .get_or_init(|| {
                self.increment("msbuild.evaluations", 1);
                evaluate()
            })
            .clone()
    }

    pub(crate) fn record_msbuild_error(&self, path: &Path, reason: String) {
        self.msbuild
            .get_or_init(Slots::default)
            .project_errors
            .entry(path.to_path_buf())
            .or_insert(reason);
    }

    pub(crate) fn msbuild_errors(&self) -> impl Iterator<Item = (PathBuf, String)> + '_ {
        self.msbuild.get().into_iter().flat_map(|slots| {
            let explicit = slots
                .project_errors
                .iter()
                .map(|entry| (entry.key().clone(), entry.value().clone()));
            let evaluated = slots.evaluations.iter().filter_map(|slot| {
                if slots.project_errors.contains_key(slot.key()) {
                    return None;
                }
                let reason = slot.value().get()?.as_ref().err()?;
                Some((slot.key().clone(), reason.clone()))
            });
            explicit.chain(evaluated)
        })
    }
}
