use crate::codebase::lockfile::{detect_manager, PackageManager};
use crate::tests::TestFramework;
use std::path::Path;

pub(crate) fn native_framework(path: &str) -> Option<TestFramework> {
    let manager = detect_manager(Path::new(path).file_name()?.to_str()?).filter(|manager| {
        matches!(
            manager,
            PackageManager::Uv | PackageManager::Poetry | PackageManager::Composer
        )
    })?;
    match manager {
        PackageManager::Composer => Some(TestFramework::Php),
        _ => Some(TestFramework::Python),
    }
}
