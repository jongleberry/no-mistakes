//! Decide whether an import leads to the target component: resolve its
//! specifier with the request's resolver, then follow barrel re-exports.

mod exports;

use super::helpers::STARRED;
use crate::codebase::import_lookup::ImportLookup;
use crate::codebase::ts_symbols::FileSymbols;
use crate::fx::{fx_set, FxHashSet};
use anyhow::Result;
use exports::{find_export, forwarded, public_name, star_sources};
use rustc_hash::FxBuildHasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The export names and import bindings of a file: `None` when the request
/// holds none for it, and the message when it cannot be read or parsed.
pub(super) type Symbols = Result<Option<Arc<FileSymbols>>, String>;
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
    ) -> Result<Option<bool>> {
        self.answer(specifier, name, member, from, false)
    }

    /// Whether `from` binding `name` from `specifier` imports the target. A
    /// namespace (`*`) imports every export.
    pub(super) fn imports(&self, specifier: &str, name: &str, from: &Path) -> Result<bool> {
        let answer = self.answer(specifier, name, None, from, true)?;
        Ok(answer.is_some())
    }

    fn answer(
        &self,
        specifier: &str,
        name: &str,
        member: Option<&str>,
        from: &Path,
        namespace_counts: bool,
    ) -> Result<Option<bool>> {
        let Some(file) = self.lookup.module(specifier, from) else {
            return Ok(None);
        };
        let member_key = member.map(str::to_string);
        let key = (file, name.to_string(), member_key, namespace_counts);
        if let Some(answer) = self.answers.get(&key) {
            return Ok(*answer);
        }
        let mut seen = fx_set();
        let answer = self.leads(specifier, name, member, from, namespace_counts, &mut seen)?;
        self.answers.insert(key, answer);
        Ok(answer)
    }

    fn leads(
        &self,
        specifier: &str,
        name: &str,
        member: Option<&str>,
        from: &Path,
        namespace_counts: bool,
        seen: &mut Seen,
    ) -> Result<Option<bool>> {
        // A render site uses one export of a namespace, not all of them.
        if name == "*" && !namespace_counts {
            let Some(member) = member else {
                return Ok(None);
            };
            let answer = self.leads(specifier, member, None, from, false, seen)?;
            return Ok(answer.map(|_| true));
        }
        let Some(file) = self.lookup.module(specifier, from) else {
            return Ok(None);
        };
        if super::helpers::same_path(&file, self.target) {
            let matching = if namespace_counts {
                super::helpers::importer_symbol_matches
            } else {
                super::helpers::callsite_symbol_matches
            };
            return Ok(matching(name, self.symbol).then_some(false));
        }
        if !seen.insert((file.clone(), name.to_string())) {
            return Ok(None);
        }
        let Some(symbols) = self.symbols_of(&file)? else {
            return Ok(None);
        };
        if name == "*" || name == STARRED {
            for export in &symbols.exports {
                if name == STARRED && public_name(export) == "default" {
                    continue;
                }
                let Some((source, imported)) = forwarded(&symbols, export) else {
                    continue;
                };
                // A plain `export *` has no name of its own.
                let imported = match export.name.as_str() {
                    "*" => STARRED,
                    _ => imported,
                };
                let answer = self.leads(source, imported, member, &file, namespace_counts, seen)?;
                if answer.is_some() {
                    return Ok(answer);
                }
            }
            return Ok(None);
        }
        if let Some(export) = find_export(&symbols, name) {
            let Some((source, imported)) = forwarded(&symbols, export) else {
                return Ok(None);
            };
            return self.leads(source, imported, member, &file, namespace_counts, seen);
        }
        if name == "default" {
            return Ok(None);
        }
        for source in star_sources(&symbols) {
            if !self.provides(source, name, &file, &mut fx_set())? {
                continue;
            }
            let answer = self.leads(source, name, member, &file, namespace_counts, seen)?;
            if answer.is_some() {
                return Ok(answer);
            }
        }
        Ok(None)
    }

    fn symbols_of(&self, file: &Path) -> Result<Option<Arc<FileSymbols>>> {
        (self.symbols)(file).map_err(anyhow::Error::msg)
    }

    /// Whether the module exports `name`, so an `export *` of it forwards it.
    fn provides(&self, specifier: &str, name: &str, from: &Path, seen: &mut Seen) -> Result<bool> {
        let Some(file) = self.lookup.module(specifier, from) else {
            return Ok(false);
        };
        if !seen.insert((file.clone(), name.to_string())) {
            return Ok(false);
        }
        let Some(symbols) = self.symbols_of(&file)? else {
            return Ok(false);
        };
        if find_export(&symbols, name).is_some() {
            return Ok(true);
        }
        for source in star_sources(&symbols) {
            if self.provides(source, name, &file, seen)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
