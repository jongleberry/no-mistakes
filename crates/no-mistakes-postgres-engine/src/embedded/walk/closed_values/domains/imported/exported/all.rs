//! Every name a module exports, read while its program is parsed, so a file
//! that imports one never has this module parsed again.
use super::{ExportedLiterals, ImportKind, Module, Program};
use std::collections::{BTreeMap, BTreeSet};

/// The literal lists and string types one module exports.
#[derive(Debug, Clone, Default)]
pub struct ModuleLiterals(BTreeMap<(String, ImportKind), ExportedLiterals>);

impl ModuleLiterals {
    pub fn collect(program: &Program<'_>, source: &str) -> Self {
        let module = Module::read(program);
        let names: BTreeSet<&String> = module
            .exports
            .keys()
            .chain(module.forwards.keys())
            .collect();
        let closed = super::derived_rows::closed(&module, program, source);
        let mut found = BTreeMap::new();
        for name in names {
            for kind in [
                ImportKind::Lookup,
                ImportKind::Type,
                ImportKind::Query,
                ImportKind::Filter,
                ImportKind::Find,
                ImportKind::Const,
                ImportKind::Catalog,
                ImportKind::Record,
            ] {
                if let Some(literals) =
                    super::literals(&module, source, name, kind, closed.as_ref())
                {
                    found.insert((name.clone(), kind), literals);
                }
            }
        }
        Self(found)
    }

    /// A private catalog whose only reader is the exported lookup.
    pub fn add_lookup(&mut self, name: String, entries: BTreeMap<String, String>) {
        self.0.insert(
            (name, ImportKind::Lookup),
            ExportedLiterals::Lookup(entries),
        );
    }

    /// Another importer may mutate this exported row via any lookup returning it.
    pub fn row_lookups<'a>(&'a self, record: &'a str) -> impl Iterator<Item = &'a String> {
        self.0.iter().filter_map(move |((name, _), value)| {
            let ExportedLiterals::Lookup(entries) = value else {
                return None;
            };
            entries.values().any(|row| row == record).then_some(name)
        })
    }

    pub fn get(&self, name: &str, kind: ImportKind) -> Option<&ExportedLiterals> {
        self.0.get(&(name.to_owned(), kind))
    }

    /// Re-export specifiers (including type-only `export type ... from`).
    pub fn follow_specifiers(&self) -> Vec<String> {
        let mut specifiers = BTreeSet::new();
        for literals in self.0.values() {
            if let ExportedLiterals::Follow { specifier, .. } = literals {
                specifiers.insert(specifier.clone());
            }
        }
        specifiers.into_iter().collect()
    }

    pub fn has_runtime_lists(&self) -> bool {
        self.0
            .iter()
            .any(|((_, kind), literals)| is_own_list(*kind, literals).is_some())
    }

    /// Keep a list this module declares for runtime reads only when the
    /// corresponding predicate says the module leaves it unwritten.
    pub fn retain_runtime_lists(
        &mut self,
        keep_strings: impl Fn(&str) -> bool,
        keep_objects: impl Fn(&str) -> bool,
    ) {
        self.0.retain(
            |(name, kind), literals| match is_own_list(*kind, literals) {
                Some(true) => keep_strings(name),
                Some(false) => keep_objects(name),
                None => true,
            },
        );
    }
}

/// Returns `Some(true)` for own string lists, `Some(false)` for own object lists.
fn is_own_list(kind: ImportKind, literals: &ExportedLiterals) -> Option<bool> {
    match (kind, literals) {
        (ImportKind::Filter | ImportKind::Find, ExportedLiterals::Values(_)) => Some(true),
        (
            ImportKind::Find | ImportKind::Catalog | ImportKind::Record,
            ExportedLiterals::Rows(_),
        ) => Some(false),
        _ => None,
    }
}
