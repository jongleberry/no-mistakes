use super::super::shared::rel_str;
use crate::codebase::dependencies::graph::SymbolIndex;
use crate::codebase::ts_symbols::{Export, ExportKind};
use std::path::Path;
use std::sync::Arc;

/// The symbol name a concrete export is indexed under. Default exports are
/// recorded under `default` regardless of the local declaration name.
pub(crate) fn export_lookup_symbol(export: &Export) -> String {
    match export.kind {
        ExportKind::Default => "default".to_string(),
        _ => export.name.clone(),
    }
}

/// True for an anonymous `export * from '...'` row, whose consumers import
/// concrete names from the re-exporting file rather than a single symbol. A
/// named `export * as ns from '...'` has a concrete public name (`ns`) and is
/// not a transparent star row.
fn is_star_reexport(export: &Export) -> bool {
    export.name == "*"
        && matches!(&export.kind, ExportKind::ReExport { imported, .. } if imported == "*")
}

fn dedup_sorted(mut paths: Vec<String>) -> Vec<String> {
    paths.sort();
    paths.dedup();
    paths
}

fn symbol_importers(index: &SymbolIndex, file: &Path, symbol: &str, root: &Path) -> Vec<String> {
    index
        .importers_of(file, symbol)
        .map(|records| {
            records
                .iter()
                .map(|(i, _, _)| rel_str(i.as_ref(), root))
                .collect()
        })
        .unwrap_or_default()
}

/// Runtime namespace imports and whole-namespace type uses count as wildcards
/// (`*`). Type-only member reads count only for the names read. Wildcards also
/// include namespace re-exports (`export * as ns`, recorded with a
/// concrete local name), and anonymous `export *` star barrels (local name
/// `*`). When `exclude_anon_star` is set (for the `default` export, which an
/// anonymous `export *` does not forward) only the anonymous star rows are
/// dropped; namespace imports and `export * as ns` still expose `.default`.
fn wildcard_importers(
    index: &SymbolIndex,
    file: &Path,
    root: &Path,
    exclude_anon_star: bool,
) -> Vec<String> {
    index
        .importers_of(file, "*")
        .map(|records| {
            records
                .iter()
                .filter(|(_, local, is_reexport)| {
                    !(exclude_anon_star && *is_reexport && local.as_ref() == "*")
                })
                .map(|(i, _, _)| rel_str(i.as_ref(), root))
                .collect()
        })
        .unwrap_or_default()
}

/// Files whose `import()`, whole-module `require()`, `import.meta.glob` match or
/// inline `import("x")` type of `file` passes `wanted`. `import("x").Name` reads `Name`, and
/// `typeof import("x")` every export.
fn loaders(
    index: &SymbolIndex,
    file: &Path,
    root: &Path,
    wanted: impl Fn(Option<&[Arc<str>]>) -> bool,
) -> Vec<String> {
    index
        .loading_files(file, wanted)
        .map(|path| rel_str(path, root))
        .collect()
}

fn names_symbol(names: &[Arc<str>], symbol: &str) -> bool {
    names.iter().any(|name| name.as_ref() == symbol)
}

/// Unique importer files that reference `(file, symbol)`, root-relative and
/// sorted. Runtime namespace imports count for every export. Type-only
/// namespace imports count only for members read unless used as a whole.
/// Includes barrel re-exporters (`export *` excludes `default`) and module
/// loads that may read the symbol.
fn importer_paths(index: &SymbolIndex, file: &Path, symbol: &str, root: &Path) -> Vec<String> {
    let mut paths = symbol_importers(index, file, symbol, root);
    if symbol != "*" {
        paths.extend(wildcard_importers(index, file, root, symbol == "default"));
        paths.extend(loaders(index, file, root, |names| {
            names.is_none_or(|names| names_symbol(names, symbol))
        }));
    }
    dedup_sorted(paths)
}

/// Importers recorded for exactly `(file, symbol)`, with no wildcard widening.
/// Used for names that are not (or no longer) exports: a namespace import, an
/// `export *` barrel and a load that may read any export do not reference the
/// deleted name, so they are left out. A load that names the symbol counts.
pub(crate) fn direct_importer_paths(
    index: &SymbolIndex,
    file: &Path,
    symbol: &str,
    root: &Path,
) -> Vec<String> {
    let mut paths = symbol_importers(index, file, symbol, root);
    paths.extend(loaders(index, file, root, |names| {
        names.is_some_and(|names| names_symbol(names, symbol))
    }));
    dedup_sorted(paths)
}

/// All importers of any symbol of `file` — the consumers of an `export *` row,
/// who import concrete names rather than the star itself.
pub(super) fn file_importer_paths(index: &SymbolIndex, file: &Path, root: &Path) -> Vec<String> {
    dedup_sorted(
        index
            .symbol_importing_files(file)
            .map(|path| rel_str(path, root))
            .collect(),
    )
}

/// Importers of a specific export row. An `export *` row resolves to its
/// concrete-name consumers and to every module load that reads something,
/// including one that passes the whole module on; every other row uses the
/// symbol lookup.
pub(crate) fn export_importer_paths(
    index: &SymbolIndex,
    file: &Path,
    export: &Export,
    root: &Path,
) -> Vec<String> {
    if is_star_reexport(export) {
        let mut paths = file_importer_paths(index, file, root);
        // A load that reads nothing, such as a preload, is not a consumer.
        paths.extend(loaders(index, file, root, |names| {
            names.is_none_or(|names| !names.is_empty())
        }));
        dedup_sorted(paths)
    } else {
        importer_paths(index, file, &export_lookup_symbol(export), root)
    }
}
