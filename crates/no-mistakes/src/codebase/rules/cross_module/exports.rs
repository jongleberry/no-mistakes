use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget};
use crate::codebase::ts_source::facts::cross_module::FileFacts;
use crate::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::Path;

mod syntax;
pub(super) use syntax::{export_name, star_source};

pub(super) struct Modules<'a> {
    pub(super) graph: &'a DepGraph,
    pub(super) facts: &'a CheckFactMap,
    pub(super) observer: Option<&'a crate::diagnostics::InvocationObserver>,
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

#[derive(Default)]
struct Resolution<'a> {
    active: FxHashSet<ExportKey<'a>>,
    completed: FxHashMap<ExportKey<'a>, Binding<'a>>,
    cycle_hits: usize,
}

impl<'a> Modules<'a> {
    pub(super) fn file(&self, path: &Path) -> Option<(&'a FileSymbols, &'a FileFacts)> {
        let file = &self.facts.ts.get(path)?.ts;
        if file.parse_error.is_some() || file.operational_error.is_some() {
            return None;
        }
        Some((file.symbols.as_deref()?, file.cross_module.as_deref()?))
    }

    pub(super) fn target(&self, file: &Path, specifier: &str) -> Option<&'a ImportTarget> {
        self.graph.import_target(file, specifier)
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
            &mut Resolution::default(),
        )
    }

    pub(super) fn named(&self, file: &'a Path, name: &'a str, type_lookup: bool) -> Binding<'a> {
        self.resolve(file, name, type_lookup, &mut Resolution::default())
    }

    fn resolve(
        &self,
        file: &'a Path,
        name: &'a str,
        type_lookup: bool,
        resolution: &mut Resolution<'a>,
    ) -> Binding<'a> {
        let Some((symbols, _)) = self.file(file) else {
            return Binding::Unknown;
        };
        if name == "*" {
            return Binding::Namespace(file);
        }
        let key = (file, name);
        if let Some(&binding) = resolution.completed.get(&key) {
            return binding;
        }
        if !resolution.active.insert(key) {
            resolution.cycle_hits += 1;
            return Binding::Missing;
        }
        if let Some(observer) = self.observer {
            observer.increment("cross_module.export_resolutions", 1);
        }
        let cycle_hits = resolution.cycle_hits;
        let result = self.export_binding(file, name, symbols, type_lookup, resolution);
        resolution.active.remove(&key);
        if resolution.cycle_hits == cycle_hits {
            resolution.completed.insert(key, result);
        }
        result
    }

    fn export_binding(
        &self,
        file: &'a Path,
        name: &'a str,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        resolution: &mut Resolution<'a>,
    ) -> Binding<'a> {
        let eligible = |export: &&Export| type_lookup || !export.is_type_only;
        if let Some(export) = symbols
            .exports
            .iter()
            .filter(eligible)
            .find(|item| export_name(item) == name)
        {
            return self.explicit_binding(file, export, symbols, type_lookup, resolution);
        }
        if name == "default" {
            return Binding::Missing;
        }
        symbols
            .exports
            .iter()
            .filter(eligible)
            .filter_map(star_source)
            .map(|source| self.follow(file, source, name, type_lookup, resolution))
            .fold(Binding::Missing, merge_star_binding)
    }

    fn explicit_binding(
        &self,
        file: &'a Path,
        export: &'a Export,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        resolution: &mut Resolution<'a>,
    ) -> Binding<'a> {
        if let ExportKind::ReExport { source, imported } = &export.kind {
            return self.follow(file, source, imported, type_lookup, resolution);
        }
        let local = export.local.as_deref().unwrap_or(&export.name);
        if type_lookup
            && self
                .file(file)
                .is_some_and(|(_, facts)| facts.never_aliases.contains(local))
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
                resolution,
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
        resolution: &mut Resolution<'a>,
    ) -> Binding<'a> {
        match self.target(file, specifier) {
            Some(ImportTarget::File(target)) => self.resolve(target, name, type_lookup, resolution),
            Some(ImportTarget::External) => Binding::External,
            _ => Binding::Unknown,
        }
    }
}

fn merge_star_binding<'a>(left: Binding<'a>, right: Binding<'a>) -> Binding<'a> {
    match (left, right) {
        (Binding::Missing, binding) | (binding, Binding::Missing) => binding,
        (left, right) if left == right => left,
        _ => Binding::Unknown,
    }
}
