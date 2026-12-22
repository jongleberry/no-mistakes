use super::{once_lock_slot, SourceStore};
use crate::codebase::dotnet::DotnetProjectFacts;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;
#[derive(Default)]
pub(super) struct Slots {
    evaluations: DashMap<(PathBuf, String), Arc<OnceLock<Evaluation>>>,
    timeouts: dashmap::DashSet<String>,
}

impl SourceStore {
    pub(crate) fn record_msbuild_timeout(&self, warning: &str) {
        self.msbuild
            .get_or_init(Slots::default)
            .timeouts
            .insert(warning.to_owned());
    }

    #[doc(hidden)]
    pub fn msbuild_timeout_warnings(&self) -> Vec<String> {
        let mut warnings: Vec<_> = self
            .msbuild
            .get()
            .into_iter()
            .flat_map(|slots| slots.timeouts.iter().map(|entry| entry.key().clone()))
            .collect();
        warnings.sort();
        warnings
    }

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
        let slots = self.msbuild.get_or_init(Slots::default);
        once_lock_slot(&slots.evaluations, key)
            .get_or_init(|| {
                if slots.timeouts.is_empty() {
                    self.increment("msbuild.evaluations", 1);
                    return evaluate();
                }
                let warning = format!("using static project analysis for `{name}` after an earlier dotnet msbuild timeout");
                self.record_msbuild_timeout(&warning);
                Err(warning)
            })
            .clone()
    }
}
