use std::path::{Path, PathBuf};

pub trait PathRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf>;
}

pub trait TestScopeMatcher {
    fn is_match(&self, root: &Path, path: &Path) -> bool;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct EmptyTestScope;

impl TestScopeMatcher for EmptyTestScope {
    fn is_match(&self, _root: &Path, _path: &Path) -> bool {
        false
    }
}
