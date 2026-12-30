use crate::codebase::lockfile::{detect_manager, PackageManager};
use crate::tests::prepared_plan::{LockfileChangedPackage, PreparedTestPlanRequest};
use crate::tests::TestFramework;
use std::path::Path;

pub(crate) fn native_manager(name: &str) -> Option<PackageManager> {
    detect_manager(name).filter(|manager| {
        matches!(
            manager,
            PackageManager::Uv | PackageManager::Poetry | PackageManager::Composer
        )
    })
}

pub(crate) fn native_framework(path: &str) -> Option<TestFramework> {
    match native_manager(Path::new(path).file_name()?.to_str()?)? {
        PackageManager::Composer => Some(TestFramework::Php),
        _ => Some(TestFramework::Python),
    }
}

pub(crate) fn applies(file: &str, framework: Option<TestFramework>) -> bool {
    framework.is_none_or(|runner| {
        native_framework(file).map_or_else(
            || crate::tests::prepared_plan::javascript_dependency_framework(framework),
            |owner| owner == runner,
        )
    })
}

impl PreparedTestPlanRequest {
    pub(in crate::tests) fn package_changes(
        &self,
    ) -> std::borrow::Cow<'_, [LockfileChangedPackage]> {
        self.package_manifest_analysis
            .with_resolution_seeds(&self.lockfile_changed_packages)
    }

    pub(crate) fn framework_packages(
        &self,
        framework: TestFramework,
    ) -> std::borrow::Cow<'_, [LockfileChangedPackage]> {
        let packages = self.package_changes();
        let accepts =
            |change: &LockfileChangedPackage| applies(&change.lockfile_rel, Some(framework));
        if packages.iter().all(accepts) {
            packages
        } else {
            std::borrow::Cow::Owned(packages.iter().filter(|p| accepts(p)).cloned().collect())
        }
    }
}
