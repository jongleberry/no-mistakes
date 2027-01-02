use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(in super::super) struct Package {
    pub(in super::super) library_name: String,
    pub(in super::super) library: Option<PathBuf>,
    pub(in super::super) legacy: bool,
    pub(in super::super) target_editions: FxHashMap<PathBuf, bool>,
    pub(in super::super) displaced_targets: PathSet,
    pub(in super::super) automatic_targets: [(&'static str, bool); 4],
    pub(in super::super) non_test_bench_entries: PathSet,
    pub(in super::super) tested_bench_entries: PathSet,
    pub(in super::super) non_test_example_entries: PathSet,
}

impl Package {
    pub(in super::super) fn legacy<'a>(&self, root: impl FnOnce() -> Option<&'a Path>) -> bool {
        if self.target_editions.is_empty() {
            return self.legacy;
        }
        root()
            .and_then(|root| self.target_editions.get(root).copied())
            .unwrap_or(self.legacy)
    }

    pub(in super::super) fn inferred_directory(
        &self,
        file: &Path,
        owner: &Path,
    ) -> Option<&'static str> {
        if self.displaced_targets.contains(file) {
            return None;
        }
        self.automatic_targets
            .iter()
            .find_map(|&(directory, enabled)| {
                let relative = enabled.then(|| file.strip_prefix(owner.join(directory)).ok())??;
                let depth = relative.components().count();
                (depth == 1 || depth == 2 && relative.ends_with("main.rs")).then_some(directory)
            })
    }

    pub(in super::super) fn is_non_test_bench_entry(&self, file: &Path, owner: &Path) -> bool {
        !self.tested_bench_entries.contains(file)
            && (self.non_test_bench_entries.contains(file)
                || (file.extension().is_some_and(|ext| ext == "rs")
                    && self.inferred_directory(file, owner) == Some("benches")))
    }

    pub(in super::super) fn is_non_test_bench_root(&self, file: &Path, owner: &Path) -> bool {
        self.is_non_test_bench_entry(file, owner)
            && self.library.as_deref() != Some(file)
            && !self.non_test_example_entries.contains(file)
            && !matches!(
                self.inferred_directory(file, owner),
                Some("tests" | "src/bin" | "examples")
            )
    }
}
