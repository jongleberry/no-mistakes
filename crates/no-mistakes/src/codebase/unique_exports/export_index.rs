use crate::codebase::ts_symbols::{Export, ExportKind, ANY_NAME};
use std::collections::HashMap;

/// The exports of one file by name, so that each read of a name is one lookup.
pub(super) struct ExportIndex<'f> {
    named: Vec<&'f Export>,
    by_name: HashMap<&'f str, Vec<&'f Export>>,
    /// `export * from` and `module.exports = require()`.
    pub(super) stars: Vec<(&'f Export, &'f str)>,
}

impl<'f> ExportIndex<'f> {
    pub(super) fn new(exports: &'f [Export]) -> Self {
        let mut stars = Vec::new();
        let mut named = Vec::new();
        let mut by_name: HashMap<&str, Vec<&Export>> = HashMap::new();
        for export in exports {
            if let Some(source) = star_source(export) {
                stars.push((export, source));
                continue;
            }
            named.push(export);
            by_name.entry(&export.name).or_default().push(export);
            if export.kind == ExportKind::Default && export.name != "default" {
                by_name.entry("default").or_default().push(export);
            }
        }
        Self {
            named,
            by_name,
            stars,
        }
    }

    /// The exports that a read of `name` gives.
    pub(super) fn read(&self, name: &str) -> &[&'f Export] {
        if name == ANY_NAME {
            return &self.named;
        }
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }
}

/// The module of `export * from` and `module.exports = require()`.
pub(super) fn star_source(export: &Export) -> Option<&str> {
    match &export.kind {
        ExportKind::ReExport { source, imported } if export.name == "*" && imported == "*" => {
            Some(source)
        }
        _ => None,
    }
}
