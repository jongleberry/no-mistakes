use super::{ExportBucket, ExportOrigin, SourceFile};
use crate::codebase::ts_symbols::{ExportForm, ExportKind, FileSymbols};
use std::sync::Arc;

/// Reads an exported import binding as the `export … from` that it equals, so
/// both spellings share one path to their origin.
pub(super) fn with_forwarded_imports(symbols: Arc<FileSymbols>) -> Arc<FileSymbols> {
    let forwarded: Vec<(usize, usize)> = symbols
        .export_forms
        .iter()
        .filter_map(|(export, form)| match form {
            ExportForm::Import(import) => Some((*export, *import)),
            ExportForm::ToolKey => None,
        })
        .collect();
    if forwarded.is_empty() {
        return symbols;
    }
    let mut symbols = Arc::unwrap_or_clone(symbols);
    for (export, import) in forwarded {
        let import = &symbols.imports[import];
        let export = &mut symbols.exports[export];
        if export.kind == ExportKind::Default {
            export.name = "default".to_string();
        }
        export.kind = ExportKind::ReExport {
            source: import.source.clone(),
            imported: import.imported.clone(),
        };
        export.is_type_only |= import.is_type_only;
        export.is_require = import.is_require;
    }
    Arc::new(symbols)
}

/// Every namespace import of one module publishes the same object.
pub(super) fn namespace_origin(file: &SourceFile) -> ExportOrigin {
    ExportOrigin {
        file: file.rel.clone(),
        line: 0,
        name: "*".to_string(),
        bucket: ExportBucket::Value,
        suppressed: false,
        suppression_location: None,
    }
}

/// A name that the tool which loads the module chose is not an API name of
/// this repository. It stays an origin for a module that re-exports it.
pub(super) fn is_tool_key(file: &SourceFile, export: usize) -> bool {
    file.symbols.export_forms.get(&export) == Some(&ExportForm::ToolKey)
        || (file.symbols.commonjs && is_tool_config(&file.rel))
}

/// `babel.config.js`, `webpack.config.prod.cjs` and `.eslintrc.js`.
fn is_tool_config(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.split('.').skip(1).any(|part| part == "config")
        || (stem.starts_with('.') && stem.ends_with("rc"))
}
