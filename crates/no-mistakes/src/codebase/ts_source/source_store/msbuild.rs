use super::{once_lock_slot, SourceStore};
use crate::codebase::dotnet::DotnetProjectFacts;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;
pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Evaluation>>>;

impl SourceStore {
    // Share the SDK result across aliases, selection and diagnostics. Errors name the project,
    // except a missing SDK. Inventory filtering, test overrides and static fallback stay caller-local.
    pub(crate) fn msbuild_project(
        &self,
        path: &Path,
        evaluate: impl FnOnce() -> Evaluation,
    ) -> Evaluation {
        self.increment("msbuild.requests", 1);
        let key = path.to_path_buf();
        once_lock_slot(self.msbuild.get_or_init(DashMap::new), key)
            .get_or_init(|| {
                self.increment("msbuild.evaluations", 1);
                evaluate()
            })
            .clone()
    }

    pub(crate) fn msbuild_errors(&self) -> impl Iterator<Item = (PathBuf, String)> + '_ {
        self.msbuild
            .get()
            .into_iter()
            .flat_map(|slots| slots.iter())
            .filter_map(|slot| {
                let reason = slot.value().get()?.as_ref().err()?;
                Some((slot.key().clone(), reason.clone()))
            })
    }
}
