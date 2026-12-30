use super::export_index::star_source;
use super::origin::resolve_export_source;
use super::types::export_source_load_kind;
use super::{ExportBucket, ExportOrigin, SourceFile};
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::codebase::ts_symbols::{ExportForm, ExportKind, FileSymbols};
use crate::codebase::workspace_resolution::WorkspaceMap;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// Reads an exported import binding as the `export … from` that it equals, so
/// both spellings share one path to their origin.
pub(super) fn with_forwarded_imports(symbols: Arc<FileSymbols>) -> Arc<FileSymbols> {
    let forwarded: Vec<(usize, usize, Option<String>)> = symbols
        .export_forms
        .iter()
        .filter_map(|(export, form)| match form {
            ExportForm::Import(import) => Some((*export, *import, None)),
            ExportForm::ImportMember(import, name) => Some((*export, *import, Some(name.clone()))),
            ExportForm::InlineData => None,
        })
        .collect();
    if forwarded.is_empty() {
        return symbols;
    }
    let mut symbols = Arc::unwrap_or_clone(symbols);
    for (export, import, member) in forwarded {
        let import = &symbols.imports[import];
        let export = &mut symbols.exports[export];
        if export.kind == ExportKind::Default {
            export.name = "default".to_string();
        }
        export.kind = ExportKind::ReExport {
            source: import.source.clone(),
            imported: member.unwrap_or_else(|| import.imported.clone()),
        };
        export.is_type_only |= import.is_type_only;
        export.is_require = import.is_require;
    }
    Arc::new(symbols)
}

/// Every namespace import of one module publishes the same object. A module that
/// only holds one `export * from` publishes the namespace of its target.
pub(super) fn namespace_origin<'a, R: ImportResolverFacade>(
    mut file: &'a SourceFile,
    files: &'a HashMap<PathBuf, SourceFile>,
    resolver: &R,
    workspace: &WorkspaceMap,
    remapper: &FrozenPathRemapper,
) -> ExportOrigin {
    let mut seen = HashSet::new();
    while let ([export], true) = (file.symbols.exports.as_slice(), seen.insert(&file.path)) {
        let target = star_source(export)
            .filter(|_| !export.is_type_only)
            .and_then(|source| {
                let load = export_source_load_kind(export);
                resolve_export_source(source, &file.path, resolver, workspace, remapper, load)
            });
        match target.and_then(|target| files.get(&target)) {
            Some(target) if !target.disabled => file = target,
            _ => break,
        }
    }
    ExportOrigin {
        file: file.rel.clone(),
        name: "*".to_string(),
        bucket: ExportBucket::Value,
        split_name: None,
        suppressed: false,
        suppression_location: None,
    }
}

/// Carry the specifier's public name through origin lookup. Its declaration
/// and independent barrels resolve to the same origin without crossing it.
pub(super) fn mark_split_type(
    mut origin: ExportOrigin,
    symbols: &FileSymbols,
    index: usize,
) -> ExportOrigin {
    if symbols.is_split_type(index) {
        origin.split_name = Some(symbols.exports[index].name.clone());
    }
    origin
}

/// A barrel may give the type a new name of its own. Only fold a second
/// meaning when the corresponding value is also published under this name.
pub(super) fn fold_split_types(occurrences: &mut Vec<super::ExportOccurrence>) {
    occurrences.retain(|item| {
        item.bucket != ExportBucket::Type
            || item.origin.split_name.as_deref() != Some(item.name.as_str())
    });
}
