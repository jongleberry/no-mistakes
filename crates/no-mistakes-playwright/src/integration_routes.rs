use crate::facts::integration::RouteOccurrence;
use std::path::{Path, PathBuf};

mod extract;
mod literals;
mod receivers;

pub use extract::collect;

pub trait ModuleResolution {
    fn resolved_path(&self, imported: &str, importing_file: &Path) -> Option<PathBuf>;
    fn strict_modules_match(
        &self,
        root: &Path,
        configured: &str,
        imported: &str,
        importing_file: &Path,
    ) -> bool;
}
