use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget};
use crate::codebase::ts_source::facts::cross_module::FileFacts;
use crate::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use crate::fx::{fx_set, FxHashSet};
use std::path::Path;

pub(super) struct Modules<'a> {
    pub(super) graph: &'a DepGraph,
    pub(super) facts: &'a CheckFactMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Binding<'a> {
    Local(&'a Path, &'a str),
    Namespace(&'a Path),
    Missing,
    Unknown,
}

impl<'a> Modules<'a> {
    pub(super) fn file(&self, path: &Path) -> Option<(&'a FileSymbols, &'a FileFacts)> {
        let file = &self.facts.ts.get(path)?.ts;
        if file.parse_error.is_some() || file.operational_error.is_some() {
            return None;
        }
        Some((file.symbols.as_deref()?, file.cross_module.as_deref()?))
    }

    pub(super) fn target(&self, file: &Path, specifier: &str) -> Option<&'a Path> {
        match self.graph.import_target(file, specifier)? {
            ImportTarget::File(path) => Some(path),
            _ => None,
        }
    }

    pub(super) fn imported(
        &self,
        file: &Path,
        specifier: &str,
        name: &'a str,
        type_lookup: bool,
    ) -> Binding<'a> {
        self.target(file, specifier)
            .map_or(Binding::Unknown, |target| {
                self.named(target, name, type_lookup)
            })
    }

    pub(super) fn named(&self, file: &'a Path, name: &'a str, type_lookup: bool) -> Binding<'a> {
        self.resolve(file, name, type_lookup, &mut fx_set())
    }

    fn resolve(
        &self,
        file: &'a Path,
        name: &'a str,
        type_lookup: bool,
        active: &mut FxHashSet<(&'a Path, &'a str)>,
    ) -> Binding<'a> {
        let Some((symbols, _)) = self.file(file) else {
            return Binding::Unknown;
        };
        if name == "*" {
            return Binding::Namespace(file);
        }
        if !active.insert((file, name)) {
            return Binding::Missing;
        }
        let result = self.export_binding(file, name, symbols, type_lookup, active);
        active.remove(&(file, name));
        result
    }

    fn export_binding(
        &self,
        file: &'a Path,
        name: &'a str,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        active: &mut FxHashSet<(&'a Path, &'a str)>,
    ) -> Binding<'a> {
        let eligible = |export: &&Export| type_lookup || !export.is_type_only;
        if let Some(export) = symbols
            .exports
            .iter()
            .filter(eligible)
            .find(|item| export_name(item) == name)
        {
            return self.explicit_binding(file, export, symbols, type_lookup, active);
        }
        if name == "default" {
            return Binding::Missing;
        }
        symbols
            .exports
            .iter()
            .filter(eligible)
            .filter_map(star_source)
            .map(|source| self.follow(file, source, name, type_lookup, active))
            .fold(Binding::Missing, merge_star_binding)
    }

    fn explicit_binding(
        &self,
        file: &'a Path,
        export: &'a Export,
        symbols: &'a FileSymbols,
        type_lookup: bool,
        active: &mut FxHashSet<(&'a Path, &'a str)>,
    ) -> Binding<'a> {
        if let ExportKind::ReExport { source, imported } = &export.kind {
            return self.follow(file, source, imported, type_lookup, active);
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
            return self.follow(file, &import.source, &import.imported, type_lookup, active);
        }
        Binding::Local(file, local)
    }

    fn follow(
        &self,
        file: &Path,
        specifier: &str,
        name: &'a str,
        type_lookup: bool,
        active: &mut FxHashSet<(&'a Path, &'a str)>,
    ) -> Binding<'a> {
        self.target(file, specifier)
            .map_or(Binding::Unknown, |target| {
                self.resolve(target, name, type_lookup, active)
            })
    }
}

pub(super) fn export_name(export: &Export) -> &str {
    if matches!(export.kind, ExportKind::Default) {
        "default"
    } else {
        &export.name
    }
}

pub(super) fn star_source(export: &Export) -> Option<&str> {
    match &export.kind {
        ExportKind::ReExport { source, imported } if imported == "*" && export.name == "*" => {
            Some(source)
        }
        _ => None,
    }
}

fn merge_star_binding<'a>(left: Binding<'a>, right: Binding<'a>) -> Binding<'a> {
    match (left, right) {
        (Binding::Missing, binding) | (binding, Binding::Missing) => binding,
        (left, right) if left == right => left,
        _ => Binding::Unknown,
    }
}
