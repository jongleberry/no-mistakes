//! Shared runtime re-export lookup over [`FileSymbols`].

use super::{Export, ExportKind, FileSymbols};

/// Where a runtime export forwards from, when another module defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportOrigin<'a> {
    /// A named export forwarded from `source` (`export { a } from`, or
    /// `import { a } from` followed by `export { a }` / `export default a`).
    Named { source: &'a str, imported: &'a str },
    /// A plain star re-export (`export * from`) forwarding every export
    /// except `default`.
    Star { source: &'a str },
    /// A namespace re-export (`export * as ns from`, `export import ns = require`,
    /// or `import * as ns from` followed by `export { ns }` / `export default ns`).
    Namespace { source: &'a str },
}

/// The name importers use for an export. A default export is recorded under the
/// name of its local binding.
pub fn export_public_name(export: &Export) -> &str {
    match export.kind {
        ExportKind::Default => "default",
        _ => export.name.as_str(),
    }
}

/// Runtime exports of a module, skipping type-only exports.
pub fn runtime_exports(symbols: &FileSymbols) -> impl Iterator<Item = &Export> {
    symbols.exports.iter().filter(|export| !export.is_type_only)
}

/// First runtime export exposed under `name`, skipping type-only exports and
/// plain star re-exports (`"*"`).
///
/// Skipping type-only exports keeps `export type { Foo } from "./types"; export * from "./Foo"`
/// from shadowing the runtime value or star re-export. Plain star re-exports
/// are omitted so callers handle them explicitly with [`runtime_star_sources`].
pub fn find_runtime_export<'a>(symbols: &'a FileSymbols, name: &str) -> Option<&'a Export> {
    runtime_exports(symbols).find(|export| {
        let public = export_public_name(export);
        public == name && public != "*"
    })
}

/// Where `export` forwards its value from, when another module defines it.
///
/// Returns `None` for type-only exports, exports backed by type-only imports,
/// and declarations defined in `symbols` itself.
pub fn runtime_export_origin<'a>(
    symbols: &'a FileSymbols,
    export: &'a Export,
) -> Option<ExportOrigin<'a>> {
    if export.is_type_only {
        return None;
    }
    if let ExportKind::ReExport { source, imported } = &export.kind {
        if imported == "*" {
            return Some(if export.name == "*" {
                ExportOrigin::Star { source }
            } else {
                ExportOrigin::Namespace { source }
            });
        }
        return Some(ExportOrigin::Named { source, imported });
    }
    let local = export.local.as_ref().unwrap_or(&export.name);
    let import = symbols
        .imports
        .iter()
        .find(|import| import.local == *local && !import.is_type_only)?;
    Some(if import.imported == "*" {
        ExportOrigin::Namespace {
            source: &import.source,
        }
    } else {
        ExportOrigin::Named {
            source: &import.source,
            imported: &import.imported,
        }
    })
}

/// Module specifiers from plain runtime `export * from "..."` declarations.
/// Excludes `export type * from` and `export * as ns from`.
pub fn runtime_star_sources(symbols: &FileSymbols) -> impl Iterator<Item = &str> {
    runtime_exports(symbols).filter_map(|export| match &export.kind {
        ExportKind::ReExport { source, imported } if export.name == "*" && imported == "*" => {
            Some(source.as_str())
        }
        _ => None,
    })
}
