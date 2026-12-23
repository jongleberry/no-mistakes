//! Decide whether an import leads to the target component: resolve its
//! specifier with the request's resolver, then follow barrel re-exports.

use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The export names and import bindings of a file, or `None` when it cannot
/// be read or parsed.
pub(super) type SymbolSource<'a> = dyn Fn(&Path) -> Option<Arc<FileSymbols>> + Sync + 'a;

pub(super) struct Linker<'a> {
    pub(super) resolver: ScopedImportResolver<'a>,
    pub(super) workspace: &'a IndexedWorkspaceMap,
    pub(super) files: &'a GraphFiles,
    pub(super) symbols: &'a SymbolSource<'a>,
    /// Canonical path of the target file.
    pub(super) target: &'a Path,
    pub(super) symbol: Option<&'a str>,
}

type Seen = HashSet<(PathBuf, String)>;

impl Linker<'_> {
    /// The file `specifier` names when `from` imports it.
    fn module(&self, specifier: &str, from: &Path) -> Option<PathBuf> {
        let kind = no_mistakes_ts_facts::extract::ImportKind::Static;
        self.resolver
            .classify_import(specifier, from, self.workspace, self.files, kind)
            .preferred_path()
            .and_then(|path| self.files.visible_path(path))
            .map(Path::to_path_buf)
    }

    /// Whether `from` rendering `name` out of `specifier` renders the target.
    pub(super) fn renders(&self, specifier: &str, name: &str, from: &Path) -> bool {
        self.leads(specifier, name, from, false, &mut Seen::new())
    }

    /// Whether `from` binding `name` from `specifier` imports the target. A
    /// namespace (`*`) imports every export.
    pub(super) fn imports(&self, specifier: &str, name: &str, from: &Path) -> bool {
        self.leads(specifier, name, from, true, &mut Seen::new())
    }

    fn leads(
        &self,
        specifier: &str,
        name: &str,
        from: &Path,
        namespace_counts: bool,
        seen: &mut Seen,
    ) -> bool {
        let Some(file) = self.module(specifier, from) else {
            return false;
        };
        if super::helpers::same_path(&file, self.target) {
            let matching = if namespace_counts {
                super::helpers::importer_symbol_matches
            } else {
                super::helpers::callsite_symbol_matches
            };
            return matching(name, self.symbol);
        }
        if !seen.insert((file.clone(), name.to_string())) {
            return false;
        }
        let Some(symbols) = (self.symbols)(&file) else {
            return false;
        };
        if name == "*" {
            return symbols.exports.iter().any(|export| {
                forwarded(&symbols, export).is_some_and(|(source, imported)| {
                    self.leads(source, imported, &file, namespace_counts, seen)
                })
            });
        }
        if let Some(export) = find_export(&symbols, name) {
            return forwarded(&symbols, export).is_some_and(|(source, imported)| {
                self.leads(source, imported, &file, namespace_counts, seen)
            });
        }
        name != "default"
            && star_sources(&symbols).any(|source| {
                self.provides(source, name, &file, &mut Seen::new())
                    && self.leads(source, name, &file, namespace_counts, seen)
            })
    }

    /// Whether the module exports `name`, so an `export *` of it forwards it.
    fn provides(&self, specifier: &str, name: &str, from: &Path, seen: &mut Seen) -> bool {
        let Some(file) = self.module(specifier, from) else {
            return false;
        };
        if !seen.insert((file.clone(), name.to_string())) {
            return false;
        }
        (self.symbols)(&file).is_some_and(|symbols| {
            find_export(&symbols, name).is_some()
                || star_sources(&symbols).any(|source| self.provides(source, name, &file, seen))
        })
    }
}

fn find_export<'a>(symbols: &'a FileSymbols, name: &str) -> Option<&'a Export> {
    symbols.exports.iter().find(|export| {
        let public = match export.kind {
            ExportKind::Default => "default",
            _ => export.name.as_str(),
        };
        public == name && public != "*"
    })
}

/// The `(specifier, exported name)` an export passes on, when another module
/// defines it: `export .. from`, or an export of an imported binding.
fn forwarded<'a>(symbols: &'a FileSymbols, export: &'a Export) -> Option<(&'a str, &'a str)> {
    if let ExportKind::ReExport { source, imported } = &export.kind {
        return Some((source, imported));
    }
    let local = export.local.as_ref().unwrap_or(&export.name);
    symbols
        .imports
        .iter()
        .find(|import| &import.local == local)
        .map(|import| (import.source.as_str(), import.imported.as_str()))
}

fn star_sources(symbols: &FileSymbols) -> impl Iterator<Item = &str> {
    symbols
        .exports
        .iter()
        .filter_map(|export| match &export.kind {
            ExportKind::ReExport { source, .. } if export.name == "*" => Some(source.as_str()),
            _ => None,
        })
}
