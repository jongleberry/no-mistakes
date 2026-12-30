//! Supplemental route facts retain runner and helper ownership. They never
//! pretend that an integration test is a browser navigation.
pub use crate::codebase::playwright_facts::integration::configured;
pub(crate) use crate::codebase::playwright_facts::integration::RouteLink;

mod edges;
mod links;
mod prepare;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
pub(crate) use edges::edges;
pub(crate) use links::prepare_links;
pub(crate) use prepare::runner_plan;

pub(crate) use no_mistakes_playwright::integration_routes::collect;
use std::path::{Path, PathBuf};

impl no_mistakes_playwright::integration_routes::ModuleResolution
    for crate::codebase::check_facts::PlaywrightModuleResolution
{
    fn resolved_path(&self, imported: &str, importing_file: &Path) -> Option<PathBuf> {
        self.resolved_path(imported, importing_file)
    }
    fn strict_modules_match(
        &self,
        root: &Path,
        configured: &str,
        imported: &str,
        importing_file: &Path,
    ) -> bool {
        self.strict_modules_match(root, configured, imported, importing_file)
    }
}
