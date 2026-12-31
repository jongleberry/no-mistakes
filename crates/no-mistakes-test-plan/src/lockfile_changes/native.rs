use no_mistakes_core::codebase::lockfile::{detect_manager, PackageManager};
use no_mistakes_core::tests::TestFramework;
use std::path::Path;

pub fn native_manager(name: &str) -> Option<PackageManager> {
    detect_manager(name).filter(|manager| {
        matches!(
            manager,
            PackageManager::Uv | PackageManager::Poetry | PackageManager::Composer
        )
    })
}

pub fn native_framework(path: &str) -> Option<TestFramework> {
    match native_manager(Path::new(path).file_name()?.to_str()?)? {
        PackageManager::Composer => Some(TestFramework::Php),
        _ => Some(TestFramework::Python),
    }
}

pub fn applies(file: &str, framework: Option<TestFramework>) -> bool {
    framework.is_none_or(|runner| {
        native_framework(file).map_or_else(
            || crate::prepared_plan::javascript_dependency_framework(framework),
            |owner| owner == runner,
        )
    })
}
