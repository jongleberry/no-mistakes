use super::GraphProjects;
use crate::codebase::ts_resolver::VisiblePathLookup;
use std::path::{Path, PathBuf};

// Resolve imported lists against the same inventory that supplies their source.
impl VisiblePathLookup for GraphProjects<'_> {
    fn contains_visible(&self, path: &Path) -> bool {
        self.sources.inventory().id_for_path(path).is_some()
    }

    fn visible_len(&self) -> usize {
        self.sources.inventory().len()
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.sources.inventory().paths().as_ref().clone()
    }

    fn visit_visible(&self, visit: &mut dyn FnMut(&Path)) {
        for path in self.sources.inventory().paths().iter() {
            visit(path);
        }
    }
}
