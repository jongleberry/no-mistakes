//! Resolve only the component details. Callsites and props still describe the
//! public file and name the caller selected.
use super::link::SymbolSource;
use crate::codebase::import_lookup::{ImportLookup, SOURCE_EXTENSIONS};
use crate::codebase::ts_symbols::{
    find_runtime_export, runtime_export_origin, runtime_star_sources, ExportOrigin,
};
use crate::fx::fx_set;
use std::path::{Path, PathBuf};

pub(super) struct Selection {
    pub file: PathBuf,
    pub name: Option<String>,
    pub missing: bool,
}

pub(super) fn resolve(
    file: &Path,
    name: Option<&str>,
    lookup: &ImportLookup<'_>,
    symbols: &SymbolSource<'_>,
) -> Selection {
    let mut selected = Selection {
        file: file.to_owned(),
        name: name.map(str::to_owned),
        missing: false,
    };
    let Some(name) = name else {
        return selected;
    };
    let mut pending = vec![(file.to_owned(), name.to_owned())];
    let mut seen = fx_set();
    let mut declaration = None;
    let mut unresolved = false;
    while let Some((path, export_name)) = pending.pop() {
        if !seen.insert((path.clone(), export_name.clone())) {
            continue;
        }
        let Some(facts) = symbols(&path) else {
            // A read failure on the explicit target already has its own diagnostic.
            unresolved |= path != file;
            selected.missing |= unresolved;
            continue;
        };
        if let Some(export) = find_runtime_export(&facts, &export_name) {
            match runtime_export_origin(&facts, export) {
                Some(ExportOrigin::Named { source, imported }) => {
                    selected.missing = true;
                    if let Some(next) = declaration_path(lookup, source, &path) {
                        pending.push((next, imported.to_owned()));
                    } else {
                        unresolved = true;
                    }
                }
                None => {
                    // Two distinct declarations reached through stars are ambiguous.
                    if declaration.is_some() {
                        selected.missing = true;
                        return selected;
                    }
                    declaration = Some((path, export_name));
                }
                Some(ExportOrigin::Namespace { source }) => {
                    unresolved |= declaration_path(lookup, source, &path).is_none();
                    selected.missing |= unresolved;
                }
                Some(ExportOrigin::Star { .. }) => {}
            }
        } else {
            selected.missing = true;
            if export_name == "default" {
                continue;
            }
            for source in runtime_star_sources(&facts) {
                if let Some(next) = declaration_path(lookup, source, &path) {
                    pending.push((next, export_name.clone()));
                } else {
                    unresolved = true;
                }
            }
        }
    }
    if let Some((path, name)) = declaration {
        selected.file = path;
        selected.name = Some(name);
        selected.missing = unresolved;
    }
    selected
}

/// An explicitly selected barrel can point outside the caller inventory.
/// Follow only relative source paths there, without widening the JSX scan.
fn declaration_path(lookup: &ImportLookup<'_>, source: &str, from: &Path) -> Option<PathBuf> {
    lookup.module(source, from).or_else(|| {
        crate::codebase::ts_resolver::relative_target_from_inventory(from, source, Path::is_file)
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| SOURCE_EXTENSIONS.contains(&ext))
            })
    })
}
