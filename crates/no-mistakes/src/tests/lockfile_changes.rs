use super::TestFramework;
use crate::codebase::lockfile::{detect_manager, PackageManager};
use std::path::Path;

#[doc(hidden)]
pub fn native_manager(name: &str) -> Option<PackageManager> {
    detect_manager(name).filter(|manager| {
        matches!(
            manager,
            PackageManager::Uv | PackageManager::Poetry | PackageManager::Composer
        )
    })
}

#[doc(hidden)]
pub fn native_framework(path: &str) -> Option<TestFramework> {
    match native_manager(Path::new(path).file_name()?.to_str()?)? {
        PackageManager::Composer => Some(TestFramework::Php),
        _ => Some(TestFramework::Python),
    }
}
