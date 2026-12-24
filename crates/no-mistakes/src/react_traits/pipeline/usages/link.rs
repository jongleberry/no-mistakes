//! Decide whether an import leads to the target component: resolve its
//! specifier with the request's resolver, then follow barrel re-exports.

use super::helpers::STARRED;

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

/// Finished walks, so a barrel is walked once per module, export name,
/// namespace member and match kind.
pub(super) type Answers = dashmap::DashMap<(PathBuf, String, Option<String>, bool), Option<bool>>;

pub(super) struct Linker<'a> {
    pub(super) resolver: ScopedImportResolver<'a>,
    pub(super) workspace: &'a IndexedWorkspaceMap,
    pub(super) files: &'a GraphFiles,
    pub(super) symbols: &'a SymbolSource<'a>,
    /// Canonical path of the target file.
    pub(super) target: &'a Path,
    pub(super) symbol: Option<&'a str>,
    pub(super) answers: Answers,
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
    /// `member` is the `Card` of `<name.Card>`. It is followed when a barrel
    /// exports `name` as a namespace, and `Some(true)` says that it was.
    pub(super) fn renders(
        &self,
        specifier: &str,
        name: &str,
        member: Option<&str>,
        from: &Path,
    ) -> Option<bool> {
        self.answer(specifier, name, member, from, false)
    }

    /// Whether `from` binding `name` from `specifier` imports the target. A
    /// namespace (`*`) imports every export.
    pub(super) fn imports(&self, specifier: &str, name: &str, from: &Path) -> bool {
        self.answer(specifier, name, None, from, true).is_some()
    }

    fn answer(
        &self,
        specifier: &str,
        name: &str,
        member: Option<&str>,
        from: &Path,
        namespace_counts: bool,
    ) -> Option<bool> {
        let file = self.module(specifier, from)?;
        let member_key = member.map(str::to_string);
        let key = (file, name.to_string(), member_key, namespace_counts);
        if let Some(answer) = self.answers.get(&key) {
            return *answer;
        }
        let mut seen = Seen::new();
        let answer = self.leads(specifier, name, member, from, namespace_counts, &mut seen);
        self.answers.insert(key, answer);
        answer
    }

    fn leads(
        &self,
        specifier: &str,
        name: &str,
        member: Option<&str>,
        from: &Path,
        namespace_counts: bool,
        seen: &mut Seen,
    ) -> Option<bool> {
        // A render site uses one export of a namespace, not all of them.
        if name == "*" && !namespace_counts {
            return self
                .leads(specifier, member?, None, from, false, seen)
                .map(|_| true);
        }
        let file = self.module(specifier, from)?;
        if super::helpers::same_path(&file, self.target) {
            let matching = if namespace_counts {
                super::helpers::importer_symbol_matches
            } else {
                super::helpers::callsite_symbol_matches
            };
            return matching(name, self.symbol).then_some(false);
        }
        if !seen.insert((file.clone(), name.to_string())) {
            return None;
        }
        let symbols = (self.symbols)(&file)?;
        if name == "*" || name == STARRED {
            return symbols.exports.iter().find_map(|export| {
                if name == STARRED && public_name(export) == "default" {
                    return None;
                }
                let (source, imported) = forwarded(&symbols, export)?;
                // A plain `export *` has no name of its own.
                let imported = match export.name.as_str() {
                    "*" => STARRED,
                    _ => imported,
                };
                self.leads(source, imported, member, &file, namespace_counts, seen)
            });
        }
        if let Some(export) = find_export(&symbols, name) {
            let (source, imported) = forwarded(&symbols, export)?;
            return self.leads(source, imported, member, &file, namespace_counts, seen);
        }
        if name == "default" {
            return None;
        }
        let through_star = star_sources(&symbols).find_map(|source| {
            if !self.provides(source, name, &file, &mut Seen::new()) {
                return None;
            }
            self.leads(source, name, member, &file, namespace_counts, seen)
        });
        through_star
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
        let public = public_name(export);
        public == name && public != "*"
    })
}

/// The name importers use for an export.
fn public_name(export: &Export) -> &str {
    match export.kind {
        ExportKind::Default => "default",
        _ => export.name.as_str(),
    }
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
