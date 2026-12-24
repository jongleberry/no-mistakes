//! Read what a module's export statements pass on.

use crate::codebase::ts_symbols::{Export, ExportKind, FileSymbols};

pub(super) fn find_export<'a>(symbols: &'a FileSymbols, name: &str) -> Option<&'a Export> {
    symbols.exports.iter().find(|export| {
        let public = public_name(export);
        public == name && public != "*"
    })
}

/// The name importers use for an export.
pub(super) fn public_name(export: &Export) -> &str {
    match export.kind {
        ExportKind::Default => "default",
        _ => export.name.as_str(),
    }
}

/// The `(specifier, exported name)` an export passes on, when another module
/// defines it: `export .. from`, or an export of an imported binding.
pub(super) fn forwarded<'a>(
    symbols: &'a FileSymbols,
    export: &'a Export,
) -> Option<(&'a str, &'a str)> {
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

pub(super) fn star_sources(symbols: &FileSymbols) -> impl Iterator<Item = &str> {
    symbols
        .exports
        .iter()
        .filter_map(|export| match &export.kind {
            ExportKind::ReExport { source, .. } if export.name == "*" => Some(source.as_str()),
            _ => None,
        })
}
