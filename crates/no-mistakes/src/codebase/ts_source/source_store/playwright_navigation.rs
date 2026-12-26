use super::SourceStore;
use no_mistakes_playwright::navigation::FileNavigation;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub(super) type Slots = Vec<OnceLock<Option<Arc<FileNavigation>>>>;

impl SourceStore {
    /// Lower Playwright navigation facts for `path` at most once per request.
    pub(crate) fn get_or_lower_playwright_navigation(
        &self,
        path: &Path,
        lower: impl FnOnce() -> Option<FileNavigation>,
    ) -> Option<Arc<FileNavigation>> {
        let id = self.inventory.id_for_normalized_path(path).or_else(|| {
            let resolved = super::read::resolve_path_preserving_symlinks(path);
            self.inventory.id_for_normalized_path(&resolved)
        })?;
        let slots = self
            .playwright_navigations
            .get_or_init(|| (0..self.inventory.len()).map(|_| OnceLock::new()).collect());
        slots
            .get(id.index())?
            .get_or_init(|| lower().map(Arc::new))
            .as_ref()
            .map(Arc::clone)
    }
}
