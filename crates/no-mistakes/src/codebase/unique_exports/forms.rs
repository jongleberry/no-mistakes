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
        suppressed: false,
        suppression_location: None,
    }
}

/// Strict mode counts the two meanings of a single specifier once. Keep the
/// local value so that another function publishing the same name still clashes.
/// Fold only the paired type's origin under that public name, including barrels.
pub(super) fn fold_split_types(
    occurrences: &mut Vec<super::ExportOccurrence>,
    files: &HashMap<PathBuf, SourceFile>,
) {
    let mut pairs = HashSet::new();
    for file in files.values() {
        let symbols = &file.symbols;
        if symbols.functions_beside_type_imports.is_empty() {
            continue;
        }
        for (index, ty) in symbols.exports.iter().enumerate() {
            if symbols.is_split_type(index) {
                pairs.insert((file.rel.as_str(), ty.name.as_str(), ty.line));
            }
        }
    }
    if pairs.is_empty() {
        return;
    }
    let paired: std::collections::BTreeSet<_> = occurrences
        .iter()
        .filter(|item| {
            item.bucket == ExportBucket::Type
                && pairs.contains(&(item.file.as_str(), item.name.as_str(), item.line))
        })
        .map(|item| (item.name.clone(), item.origin.clone()))
        .collect();
    occurrences.retain(|item| {
        item.bucket != ExportBucket::Type
            || !paired.contains(&(item.name.clone(), item.origin.clone()))
    });
}
