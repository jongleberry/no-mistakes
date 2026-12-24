//! The files that `new URL("file", import.meta.url)` can name.
//!
//! By the URL standard the path is relative to the module. Bundlers also resolve a
//! path that does not start with `./` or `../` as a module: Vite's resolver for these
//! URLs looks beside the module first, and adds neither an extension nor an index
//! file. An alias of the bundler's own config is not read here.

use super::{
    emitted_module_paths, normalize_path, ImportResolver, ImportResolverFacade,
    ScopedImportResolver,
};
use crate::ts_resources::ResourceCall;
use crate::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};

/// The paths that `call` in `importer` can name, best first. The first one that is
/// in the project is the target. Empty for a file read or a glob.
pub fn module_url_candidates(
    call: &ResourceCall,
    importer: &Path,
    resolver: &dyn ImportResolverFacade,
    workspace: &IndexedWorkspaceMap,
) -> Vec<PathBuf> {
    let Some(beside) = call.module_url_path(importer) else {
        return Vec::new();
    };
    // A relative path needs no tsconfig, so none is selected for it. An ignored build
    // output beside the module is not in the project, but it still is the file that
    // the URL names.
    if call.names_relative_path() || beside.is_file() {
        return emitted_module_paths(&beside);
    }
    let specifier = call.path.value.as_str();
    let mapped = resolver.mapped_paths(specifier, importer);
    let conditions = resolver.custom_conditions(importer);
    let packaged = workspace.named_paths(specifier, importer, conditions);
    std::iter::once(beside)
        .chain(mapped)
        .chain(packaged)
        .flat_map(|path| emitted_module_paths(&path))
        .collect()
}

impl ImportResolver<'_> {
    pub(super) fn mapped_paths(&self, specifier: &str) -> Vec<PathBuf> {
        let config = self.tsconfig();
        let anchor = config.base_url.as_ref().unwrap_or(&config.paths_dir);
        let aliased = self
            .matching_aliases(specifier)
            .flat_map(|(capture, replacements)| {
                let paths = replacements.iter();
                paths.map(move |path| anchor.join(path.replace('*', &capture)))
            });
        let based = config.base_url.iter().map(|base| base.join(specifier));
        aliased
            .chain(based)
            .map(|path| normalize_path(&path))
            .collect()
    }
}

impl ScopedImportResolver<'_> {
    pub(super) fn mapped_paths(&self, specifier: &str, importer: &Path) -> Vec<PathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importer) {
            return resolver.mapped_paths(specifier);
        }
        self.resolver_for(importer).mapped_paths(specifier)
    }
}
