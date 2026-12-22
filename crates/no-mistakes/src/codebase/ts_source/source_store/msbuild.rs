use super::{once_lock_slot, SourceStore};
use crate::codebase::dotnet::DotnetProjectFacts;
use crate::invocation::RepoPath;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Evaluation = Result<DotnetProjectFacts, String>;
pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Evaluation>>>;

impl SourceStore {
    // Share the SDK result across aliases, selection and diagnostics. Errors name the
    // project. Inventory filtering, test overrides and static fallback stay caller-local.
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
}

use crate::codebase::check_outcome::CheckFailure;

impl SourceStore {
    // Test discovery can evaluate projects even for JS-only rules. Only consumers
    // of the project contents can make a static fallback change the answer.
    pub(crate) fn use_msbuild_project(&self, path: &Path) {
        self.msbuild_consumers
            .get_or_init(Default::default)
            .insert(path.to_owned());
    }

    #[doc(hidden)]
    pub fn msbuild_failures(&self, root: &Path) -> Vec<CheckFailure> {
        let Some(slots) = self.msbuild.get() else {
            return Vec::new();
        };
        let mut failures = Vec::new();
        let mut missing = Vec::new();
        for slot in slots {
            let Some(Err(reason)) = slot.value().get() else {
                continue;
            };
            let path = slot.key();
            let file = path.strip_prefix(root).unwrap_or(path);
            let blocking = self
                .msbuild_consumers
                .get()
                .is_some_and(|paths| paths.contains(path));
            let consumer = if blocking {
                "dotnet"
            } else {
                "dotnet-test-filter"
            };
            let message = reason.replace(&RepoPath::slash_os_display(root), ".");
            if message.starts_with("dotnet executable unavailable:") {
                missing.push((consumer, RepoPath::slash_os_display(file), message));
                continue;
            }
            let mut failure = CheckFailure::new(
                consumer,
                format!("{message}; using static project analysis"),
            );
            failure.file = Some(file.to_owned());
            failures.push(failure);
        }
        missing.sort();
        if let Some((consumer, _, message)) = missing.first() {
            let names = missing
                .iter()
                .map(|(_, name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            failures.push(CheckFailure::new(
                *consumer,
                format!("{message}; using static project analysis for {names}"),
            ));
        }
        failures.sort();
        failures
    }
}
