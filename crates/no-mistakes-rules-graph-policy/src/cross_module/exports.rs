use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ImportTarget};
use no_mistakes_core::codebase::ts_source::facts::cross_module::{jsx, FileFacts};
use no_mistakes_core::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use no_mistakes_core::fx::{fx_set, FxHashSet};
use std::path::Path;

mod syntax;
pub(super) use syntax::{export_name, star_source};

pub(super) struct Modules<'a> {
    pub(super) graph: &'a DepGraph,
    pub(super) facts: &'a CheckFactMap,
    pub(super) observer: Option<&'a no_mistakes_core::diagnostics::InvocationObserver>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Binding<'a> {
    Local(&'a Path, &'a str),
    Namespace(&'a Path),
    External,
    Missing,
    Unknown,
}

type ExportKey<'a> = (&'a Path, &'a str);

impl<'a> Modules<'a> {
    fn file(&self, path: &Path) -> Option<(&'a FileSymbols, &'a FileFacts)> {
        let file = &self.facts.ts.get(path)?.ts;
        if file.parse_error.is_some() || file.operational_error.is_some() {
            return None;
        }
        Some((file.symbols.as_deref()?, file.cross_module.as_deref()?))
    }

    pub(super) fn types(&self, path: &Path) -> Option<(&'a FileSymbols, &'a FxHashSet<String>)> {
        let (symbols, facts) = self.file(path)?;
        Some((symbols, facts.never_aliases.as_ref()?))
    }

    pub(super) fn jsx(&self, path: &Path) -> Option<(&'a FileSymbols, &'a jsx::FileFacts)> {
        let (symbols, facts) = self.file(path)?;
        Some((symbols, facts.jsx.as_ref()?))
    }

    pub(super) fn target(
        &self,
        file: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&'a ImportTarget> {
        self.graph.import_target_for_kind(file, specifier, kind)
    }

    pub(super) fn imported(
        &self,
        file: &Path,
        specifier: &str,
        name: &'a str,
        type_lookup: bool,
    ) -> Binding<'a> {
        self.follow(
            file,
            specifier,
            name,
            type_lookup,
            ImportKind::Static,
            &mut fx_set(),
        )
    }

    pub(super) fn named(&self, file: &'a Path, name: &'a str, type_lookup: bool) -> Binding<'a> {
        self.resolve(file, name, type_lookup, &mut fx_set())
    }

    fn resolve(
        &self,
        file: &'a Path,
        name: &'a str,
        type_lookup: bool,
        seen: &mut FxHashSet<ExportKey<'a>>,
    ) -> Binding<'a> {
        let symbols = if type_lookup {
            self.types(file).map(|(symbols, _)| symbols)
        } else {
            self.file(file).map(|(symbols, _)| symbols)
        };
        let Some(symbols) = symbols else {
            return Binding::Unknown;
        };
        if name == "*" {
            return Binding::Namespace(file);
        }
        // Repeated paths contribute the same bindings to the root lookup.
        if !seen.insert((file, name)) {
            return Binding::Missing;
        }
        if let Some(observer) = self.observer {
            observer.increment("cross_module.export_resolutions", 1);
        }
        self.export_binding(file, name, symbols, type_lookup, seen)
    }

    fn export_binding(
        &self,
        file: &'a Path,
        name: &'a str,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        seen: &mut FxHashSet<ExportKey<'a>>,
    ) -> Binding<'a> {
        let eligible = |export: &&Export| type_lookup || !export.is_type_only;
        if let Some(export) = symbols
            .exports
            .iter()
            .filter(eligible)
            .find(|item| export_name(item) == name)
        {
            return self.explicit_binding(file, export, symbols, type_lookup, seen);
        }
        if name == "default" {
            return Binding::Missing;
        }
        symbols
            .exports
            .iter()
            .filter(eligible)
            .filter_map(|export| {
                star_source(export).map(|source| (source, import_kind(export.is_type_only)))
            })
            .map(|(source, kind)| self.follow(file, source, name, type_lookup, kind, seen))
            .fold(Binding::Missing, merge_star_binding)
    }

    fn explicit_binding(
        &self,
        file: &'a Path,
        export: &'a Export,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        seen: &mut FxHashSet<ExportKey<'a>>,
    ) -> Binding<'a> {
        if let ExportKind::ReExport { source, imported } = &export.kind {
            return self.follow(
                file,
                source,
                imported,
                type_lookup,
                import_kind(export.is_type_only),
                seen,
            );
        }
        let local = export.local.as_deref().unwrap_or(&export.name);
        if type_lookup
            && self
                .types(file)
                .is_some_and(|(_, aliases)| aliases.contains(local))
        {
            return Binding::Local(file, local);
        }
        if let Some(import) = symbols
            .imports
            .iter()
            .find(|item| item.local == local && (type_lookup || !item.is_type_only))
        {
            return self.follow(
                file,
                &import.source,
                &import.imported,
                type_lookup,
                import_kind(import.is_type_only),
                seen,
            );
        }
        Binding::Local(file, local)
    }

    fn follow(
        &self,
        file: &Path,
        specifier: &str,
        name: &'a str,
        type_lookup: bool,
        kind: ImportKind,
        seen: &mut FxHashSet<ExportKey<'a>>,
    ) -> Binding<'a> {
        match self.target(file, specifier, kind) {
            Some(ImportTarget::File(target)) => self.resolve(target, name, type_lookup, seen),
            Some(ImportTarget::External) => Binding::External,
            _ => Binding::Unknown,
        }
    }
}

include!("exports_helpers.rs");
