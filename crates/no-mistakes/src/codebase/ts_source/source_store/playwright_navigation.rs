use super::read::once_lock_slot;
use super::SourceStore;
use dashmap::DashMap;
use no_mistakes_playwright::navigation::FileNavigation;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Option<Arc<FileNavigation>>>>>;

impl SourceStore {
    /// Lower Playwright navigation facts for `path` at most once per request,
    /// releasing the map shard lock before running `lower`.
    pub(crate) fn get_or_lower_playwright_navigation(
        &self,
        path: &Path,
        lower: impl FnOnce() -> Option<Arc<FileNavigation>>,
    ) -> Option<Arc<FileNavigation>> {
        let map = self.playwright_navigations.get_or_init(DashMap::new);
        let slot = once_lock_slot(map, path.to_path_buf());
        slot.get_or_init(lower).clone()
    }
}
