use super::{once_lock_slot, SourceStore};
use crate::codebase::dotnet::DotnetProjectFacts;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;
pub(super) type Slots = DashMap<(PathBuf, String), Arc<OnceLock<Evaluation>>>;

impl SourceStore {
    // Share the SDK result across selection and diagnostics. Errors name the configured
    // project. Inventory filtering, test overrides and static fallback stay caller-local.
    pub(crate) fn msbuild_project(
        &self,
        path: &Path,
        name: &str,
        evaluate: impl FnOnce() -> Evaluation,
    ) -> Evaluation {
        self.increment("msbuild.requests", 1);
        let key = (path.to_path_buf(), name.to_owned());
        once_lock_slot(self.msbuild.get_or_init(DashMap::new), key)
            .get_or_init(|| {
                self.increment("msbuild.evaluations", 1);
                evaluate()
            })
            .clone()
    }
}
