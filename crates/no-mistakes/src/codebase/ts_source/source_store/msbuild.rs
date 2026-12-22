use super::{once_lock_slot, SourceStore};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::dotnet::DotnetProjectFacts;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;
#[derive(Default)]
pub(super) struct Slots {
    evaluations: DashMap<PathBuf, Arc<OnceLock<Evaluation>>>,
    timeouts: DashMap<PathBuf, String>,
}

impl SourceStore {
    pub(crate) fn record_msbuild_timeout(&self, path: &Path, warning: &str) {
        self.msbuild
            .get_or_init(Slots::default)
            .timeouts
            .insert(path.to_owned(), warning.to_owned());
    }

    #[doc(hidden)]
    pub fn msbuild_failures(&self, root: &Path) -> Vec<CheckFailure> {
        let mut failures = Vec::new();
        if let Some(slots) = self.msbuild.get() {
            for entry in &slots.timeouts {
                let mut failure = CheckFailure::new("dotnet-project", entry.value().clone());
                failure.file = Some(
                    entry
                        .key()
                        .strip_prefix(root)
                        .unwrap_or(entry.key())
                        .to_path_buf(),
                );
                failures.push(failure);
            }
        }
        failures.sort();
        failures
    }

    // Share the SDK result across aliases, selection and diagnostics. Errors name the
    // project. Inventory filtering, test overrides and static fallback stay caller-local.
    pub(crate) fn msbuild_project(
        &self,
        path: &Path,
        evaluate: impl FnOnce() -> Evaluation,
    ) -> Evaluation {
        self.increment("msbuild.requests", 1);
        let key = path.to_path_buf();
        let slots = self.msbuild.get_or_init(Slots::default);
        once_lock_slot(&slots.evaluations, key)
            .get_or_init(|| {
                self.increment("msbuild.evaluations", 1);
                evaluate()
            })
            .clone()
    }
}
