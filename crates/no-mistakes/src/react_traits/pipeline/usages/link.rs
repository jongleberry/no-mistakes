//! Decide whether an import leads to the target component: resolve its
//! specifier with the request's resolver, then follow barrel re-exports.

use super::helpers::STARRED;
use crate::codebase::import_lookup::ImportLookup;
use crate::codebase::ts_symbols::{
    export_public_name, find_runtime_export, runtime_export_origin, runtime_exports,
    runtime_star_sources, ExportOrigin, FileSymbols,
};
use crate::fx::{fx_set, FxHashSet};
use rustc_hash::FxBuildHasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The export names and import bindings of a file: `None` when the request
/// holds none for it, or when it cannot be read or parsed.
pub(super) type Symbols = Option<Arc<FileSymbols>>;
pub(super) type SymbolSource<'a> = dyn Fn(&Path) -> Symbols + Sync + 'a;

/// Finished walks, so a barrel is walked once per module, export name,
/// namespace member and match kind.
pub(super) type Answers =
    dashmap::DashMap<(PathBuf, String, Option<String>, bool), Option<bool>, FxBuildHasher>;

pub(super) struct Linker<'a> {
    pub(super) lookup: ImportLookup<'a>,
    pub(super) symbols: &'a SymbolSource<'a>,
    /// Canonical path of the target file.
    pub(super) target: &'a Path,
    pub(super) symbol: Option<&'a str>,
    pub(super) answers: Answers,
}

type Seen = FxHashSet<(PathBuf, String)>;

impl Linker<'_> {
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
        let file = self.lookup.module(specifier, from)?;
        let member_key = member.map(str::to_string);
        let key = (file, name.to_string(), member_key, namespace_counts);
        if let Some(answer) = self.answers.get(&key) {
            return *answer;
        }
        let mut seen = fx_set();
        let answer = self.resolved(&key.0, name, member, namespace_counts, &mut seen);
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
        let file = self.lookup.module(specifier, from)?;
        self.resolved(&file, name, member, namespace_counts, seen)
    }

    // The initial module was already resolved to look up the cached answer.
    fn resolved(
        &self,
        file: &Path,
        name: &str,
        member: Option<&str>,
        namespace_counts: bool,
        seen: &mut Seen,
    ) -> Option<bool> {
        // A render site uses one export of a namespace, not all of them.
        if name == "*" && !namespace_counts {
            let member = member?;
            let answer = self.resolved(file, member, None, false, seen);
            return answer.map(|_| true);
        }
        if super::helpers::same_path(file, self.target) {
            let matching = if namespace_counts {
                super::helpers::importer_symbol_matches
            } else {
                super::helpers::callsite_symbol_matches
            };
            return matching(name, self.symbol).then_some(false);
        }
        if !seen.insert((file.to_path_buf(), name.to_string())) {
            return None;
        }
        let symbols = (self.symbols)(file)?;
        if name == "*" || name == STARRED {
            for export in runtime_exports(&symbols) {
                if name == STARRED && export_public_name(export) == "default" {
                    continue;
                }
                let Some(origin) = runtime_export_origin(&symbols, export) else {
                    continue;
                };
                let (source, imported) = origin_target(origin);
                let answer = self.leads(source, imported, member, file, namespace_counts, seen);
                if answer.is_some() {
                    return answer;
                }
            }
            return None;
        }
        if let Some(export) = find_runtime_export(&symbols, name) {
            let origin = runtime_export_origin(&symbols, export)?;
            let (source, imported) = origin_target(origin);
            return self.leads(source, imported, member, file, namespace_counts, seen);
        }
        if name == "default" {
            return None;
        }
        for source in runtime_star_sources(&symbols) {
            if !self.provides(source, name, file, &mut fx_set()) {
                continue;
            }
            let answer = self.leads(source, name, member, file, namespace_counts, seen);
            if answer.is_some() {
                return answer;
            }
        }
        None
    }

    /// Whether the module exports `name`, so an `export *` of it forwards it.
    fn provides(&self, specifier: &str, name: &str, from: &Path, seen: &mut Seen) -> bool {
        let Some(file) = self.lookup.module(specifier, from) else {
            return false;
        };
        if !seen.insert((file.clone(), name.to_string())) {
            return false;
        }
        let Some(symbols) = (self.symbols)(&file) else {
            return false;
        };
        if find_runtime_export(&symbols, name).is_some() {
            return true;
        }
        for source in runtime_star_sources(&symbols) {
            if self.provides(source, name, &file, seen) {
                return true;
            }
        }
        false
    }
}

fn origin_target(origin: ExportOrigin<'_>) -> (&str, &str) {
    match origin {
        ExportOrigin::Named { source, imported } => (source, imported),
        // A plain `export *` has no name of its own.
        ExportOrigin::Star { source } => (source, STARRED),
        ExportOrigin::Namespace { source } => (source, "*"),
    }
}
