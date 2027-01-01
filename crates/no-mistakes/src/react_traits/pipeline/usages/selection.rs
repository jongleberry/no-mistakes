//! Resolve only the component details. Callsites and props still describe the
//! public file and name the caller selected.
use super::link::SymbolSource;
use crate::codebase::import_lookup::ImportLookup;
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
    while let Some((path, export_name)) = pending.pop() {
        if !seen.insert((path.clone(), export_name.clone())) {
            continue;
        }
        let Some(facts) = symbols(&path) else {
            // A read failure on the explicit target already has its own diagnostic.
            selected.missing |= path != file;
            continue;
        };
        if let Some(export) = find_runtime_export(&facts, &export_name) {
            match runtime_export_origin(&facts, export) {
                Some(ExportOrigin::Named { source, imported }) => {
                    selected.missing = true;
                    if let Some(next) = lookup.module(source, &path) {
                        pending.push((next, imported.to_owned()));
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
                _ => {}
            }
        } else if export_name != "default" {
            for source in runtime_star_sources(&facts) {
                selected.missing = true;
                if let Some(next) = lookup.module(source, &path) {
                    pending.push((next, export_name.clone()));
                }
            }
        }
    }
    if let Some((path, name)) = declaration {
        selected.file = path;
        selected.name = Some(name);
        selected.missing = false;
    }
    selected
}
