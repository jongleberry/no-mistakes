//! The files that `new URL("file", import.meta.url)` can name.
//!
//! By the URL standard the path is relative to the module. Bundlers resolve a path
//! that does not start with `./` or `../` as a module when no such file exists: Vite
//! calls this `preferRelative`, and guesses neither an extension nor an index file.

use super::{
    emitted_module_paths, normalize_path, ImportResolver, ImportResolverFacade,
    ScopedImportResolver,
};
use crate::ts_resources::ResourceCall;
use crate::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};

impl ImportResolver<'_> {
    /// The paths that `call` in `importer` can name, best first. The first one that
    /// is in the project is the target. Empty for a file read or a glob.
    pub fn module_url_candidates(
        &self,
        call: &ResourceCall,
        importer: &Path,
        workspace: &IndexedWorkspaceMap,
        conditions: &[String],
    ) -> Vec<PathBuf> {
        let Some(beside) = call.module_url_path(importer) else {
            return Vec::new();
        };
        // An ignored build output beside the module is not in the project, but it
        // still is the file that the URL names.
        if call.names_relative_path() || beside.exists() {
            return emitted_module_paths(&beside);
        }
        let specifier = call.path.value.as_str();
        let config = self.tsconfig();
        let anchor = config.base_url.as_ref().unwrap_or(&config.paths_dir);
        let aliased: Vec<_> = self
            .matching_aliases(specifier)
            .flat_map(|(capture, replacements)| {
                let paths = replacements.iter();
                paths.map(move |path| anchor.join(path.replace('*', &capture)))
            })
            .collect();
        // An alias wins over a package of the same name, as it does for an import.
        let packaged = if aliased.is_empty() {
            workspace.named_paths(specifier, importer, conditions)
        } else {
            Vec::new()
        };
        let based = config.base_url.iter().map(|base| base.join(specifier));
        std::iter::once(beside)
            .chain(aliased)
            .chain(based)
            .chain(packaged)
            .flat_map(|path| emitted_module_paths(&normalize_path(&path)))
            .collect()
    }
}

impl ScopedImportResolver<'_> {
    /// [`ImportResolver::module_url_candidates`] with the config of `importer`.
    pub fn module_url_candidates(
        &self,
        call: &ResourceCall,
        importer: &Path,
        workspace: &IndexedWorkspaceMap,
    ) -> Vec<PathBuf> {
        let conditions = self.custom_conditions(importer);
        if let Some(resolver) = self.fixed_resolver_for(importer) {
            return resolver.module_url_candidates(call, importer, workspace, conditions);
        }
        self.resolver_for(importer)
            .module_url_candidates(call, importer, workspace, conditions)
    }
}
