use super::super::RustTestFacts;
use std::path::Path;

impl RustTestFacts {
    #[doc(hidden)]
    pub fn failed_test_target_or_helper(&self, path: &Path) -> bool {
        self.failed.contains(path)
            && (self.test_module_targets.contains_key(path)
                || self.explicit_test_helper(path)
                || self.unparsed_test_readers.contains(path))
    }

    /// Unit tests in an unparsed library or binary can read a benchmark's
    /// files, so those files cannot be skipped as benchmark-only.
    pub(in super::super) fn has_failed_benchmark_reader(&self) -> bool {
        self.failed.iter().any(|path| {
            self.failed_test_target_or_helper(path) || self.compiled.product.contains(path)
        })
    }
}
