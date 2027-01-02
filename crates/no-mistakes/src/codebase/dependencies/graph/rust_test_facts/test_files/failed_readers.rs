use super::super::RustTestFacts;
use std::path::Path;

impl RustTestFacts {
    #[doc(hidden)]
    pub fn failed_test_target_or_helper(&self, path: &Path) -> bool {
        self.failed.contains(path)
            && (self.test_module_targets.contains_key(path) || self.explicit_test_helper(path))
    }

    pub(in super::super) fn has_failed_test_target_or_helper(&self) -> bool {
        self.failed
            .iter()
            .any(|path| self.failed_test_target_or_helper(path))
    }
}
