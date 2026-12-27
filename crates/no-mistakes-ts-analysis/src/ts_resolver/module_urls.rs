//! The files that `new URL("file", import.meta.url)` can name.
//!
//! By the URL standard the path is relative to the module. Bundlers also resolve a
//! path that does not start with `./` or `../` as a module: Vite's resolver for these
//! URLs looks beside the module first, and adds neither an extension nor an index
//! file. An alias of the bundler's own config is not read here.

use super::{
    is_relative_specifier, literal_directory_wins, normalize_path, recorded_file_wins,
    strip_specifier_query_fragment, ImportResolver, ImportResolverFacade, MappedPrefixEntry,
    ScopedImportResolver,
};
use crate::ts_resources::ResourceCall;
use crate::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};

/// The paths that `call` in `importer` can name, best first. The target is at the
/// first one where [`super::emitted_module_paths`] finds a file of the project, so an
/// emitted file and its source stay together. Empty for a file read or a glob.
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
        return vec![beside];
    }
    let specifier = call.path.value.as_str();
    let mapped = resolver.mapped_paths(specifier, importer);
    let conditions = resolver.custom_conditions(importer);
    let packaged = workspace.named_paths(specifier, importer, conditions);
    let modules = mapped.into_iter().chain(packaged);
    std::iter::once(beside).chain(modules).collect()
}

/// Additional package targets for test plans. Keep these separate so a
/// confirmed default export does not hide a possible conditioned export.
#[doc(hidden)]
pub fn possible_module_url_paths(
    call: &ResourceCall,
    importer: &Path,
    resolver: &dyn ImportResolverFacade,
    workspace: &IndexedWorkspaceMap,
) -> Vec<PathBuf> {
    if call.names_relative_path()
        || call
            .module_url_path(importer)
            .is_none_or(|path| path.is_file())
    {
        return Vec::new();
    }
    let conditions = resolver.possible_custom_conditions(importer);
    if conditions.is_empty() {
        return Vec::new();
    }
    workspace.named_paths(&call.path.value, importer, conditions)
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

    pub(super) fn mapped_prefix_paths(&self, prefix: &str) -> Vec<MappedPrefixEntry> {
        let config = self.tsconfig();
        let anchor = config.base_url.as_ref().unwrap_or(&config.paths_dir);
        let mut results = Vec::new();
        for (alias, replacements) in &config.paths {
            let (exact, targets): (bool, Vec<(PathBuf, bool)>) = match alias.split_once('*') {
                None if alias.starts_with(prefix) => (
                    true,
                    replacements
                        .iter()
                        .map(|path| (normalize_path(&anchor.join(path)), path.ends_with('/')))
                        .collect(),
                ),
                Some((before, after))
                    if before.starts_with(prefix)
                        && (before.len() > prefix.len() || !after.is_empty()) =>
                {
                    (
                        false,
                        replacements
                            .iter()
                            .map(|path| {
                                let target = path.split_once('*').map_or(path.as_str(), |(b, _)| b);
                                (normalize_path(&anchor.join(target)), target.ends_with('/'))
                            })
                            .collect(),
                    )
                }
                _ => (false, Vec::new()),
            };
            if !targets.is_empty() {
                results.push(MappedPrefixEntry { exact, targets });
            }
        }
        results
    }
}

impl ScopedImportResolver<'_> {
    pub(super) fn mapped_paths(&self, specifier: &str, importer: &Path) -> Vec<PathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importer) {
            return resolver.mapped_paths(specifier);
        }
        self.resolver_for(importer).mapped_paths(specifier)
    }

    pub(super) fn mapped_prefix_paths(
        &self,
        prefix: &str,
        importer: &Path,
    ) -> Vec<MappedPrefixEntry> {
        if let Some(resolver) = self.fixed_resolver_for(importer) {
            return resolver.mapped_prefix_paths(prefix);
        }
        self.resolver_for(importer).mapped_prefix_paths(prefix)
    }

    /// Visit mappings through the recorded winner. An earlier directory may
    /// have lost its main, allowing a later replacement to win.
    #[doc(hidden)]
    pub fn visit_mapped_directories(
        &self,
        importer: &Path,
        specifier: &str,
        resolved: Option<&Path>,
        sources: &dyn crate::source_access::SourceAccess,
        mut visit: impl FnMut(&Path),
    ) {
        let stripped = strip_specifier_query_fragment(specifier);
        if is_relative_specifier(stripped) || Path::new(stripped).is_absolute() {
            return;
        }
        let literal = (specifier != stripped && !specifier.contains('?')).then_some(specifier);
        let mut bases = literal
            .into_iter()
            .chain([stripped])
            .flat_map(|name| self.mapped_paths(name, importer))
            .peekable();
        while let Some(base) = bases.next() {
            if recorded_file_wins(&base, stripped, resolved) {
                return;
            }
            visit(&base);
            if bases.peek().is_some()
                && resolved.is_some_and(|target| literal_directory_wins(&base, target, sources))
            {
                return;
            }
        }
    }
}
