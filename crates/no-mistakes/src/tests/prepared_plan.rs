use super::TestFramework;
use std::path::PathBuf;

#[doc(hidden)]
pub mod revisions;

#[doc(hidden)]
#[derive(Clone, Debug)]
pub enum ResolutionChange {
    None,
    Named,
    Directory(PathBuf),
}
#[derive(Clone, Debug)]
pub struct LockfileChangedPackage {
    pub package_name: String,
    pub lockfile_rel: String,
    #[doc(hidden)]
    pub manifest_scope: Vec<PathBuf>,
    #[doc(hidden)]
    pub resolution_change: ResolutionChange,
    pub warn_if_untraceable: bool,
}

pub fn javascript_dependency_framework(framework: Option<TestFramework>) -> bool {
    matches!(
        framework,
        None | Some(
            TestFramework::Vitest
                | TestFramework::Playwright
                | TestFramework::Jest
                | TestFramework::Bun
                | TestFramework::Node
        )
    )
}
