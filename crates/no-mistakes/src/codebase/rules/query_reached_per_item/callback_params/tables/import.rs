//! The module, and the export of it, that a value names.
use super::super::resolve_import::find_import_binding;
use super::bound::declared_value;
use super::judge::Origin;
use super::TableScope;
use crate::codebase::dependencies::extract::{ImportKind, ImportedBindingKind, ValueExpression};
use crate::codebase::dependencies::graph::ImportTarget;
use std::path::Path;

/// An `import`, or what a `require(..)` call returns.
pub(super) struct Import<'a> {
    pub specifier: &'a str,
    /// `None` for the whole module.
    pub export: Option<String>,
    pub kind: ImportKind,
}

impl<'a> Import<'a> {
    fn required(specifier: &'a str) -> Self {
        Self {
            specifier,
            export: None,
            kind: ImportKind::Require,
        }
    }

    pub(super) fn target(
        &self,
        scope: &TableScope<'a>,
        importer: &Path,
    ) -> Option<&'a ImportTarget> {
        scope
            .graph
            .import_target_for_kind(importer, self.specifier, self.kind)
    }

    /// The file of this repository that the import loads.
    pub(super) fn file(&self, scope: &TableScope<'a>, importer: &Path) -> Option<&'a Path> {
        match self.target(scope, importer) {
            Some(ImportTarget::File(file)) => Some(file.as_path()),
            _ => None,
        }
    }

    pub(super) fn member(mut self, key: &str) -> Self {
        self.export = Some(match self.export {
            Some(root) => format!("{root}.{key}"),
            None => key.to_string(),
        });
        self
    }
}

pub(super) fn import_of<'a>(
    origin: Origin<'a>,
    name: &str,
    binding: Option<usize>,
) -> Option<Import<'a>> {
    if !matches!(binding, None | Some(0)) {
        return None;
    }
    let Some(import) = find_import_binding(origin.ts, name) else {
        let loaded = origin.ts.table_calls.import_equals.get(name);
        return loaded.map(|specifier| Import::required(specifier));
    };
    Some(Import {
        specifier: &import.specifier,
        export: match import.kind {
            ImportedBindingKind::Named => Some(import.imported.clone()),
            ImportedBindingKind::Default => Some("default".to_string()),
            ImportedBindingKind::Namespace => None,
        },
        kind: ImportKind::Static,
    })
}

/// The module that the call at one place loads, when it is `require(..)`.
pub(super) fn required(origin: Origin<'_>, start: u32, end: u32) -> Option<Import<'_>> {
    let modules = &origin.ts.table_calls.required;
    modules
        .get(&(start, end))
        .map(|specifier| Import::required(specifier))
}

/// What `value` names, through `const` names of the same file.
pub(super) fn import_value<'a>(origin: Origin<'a>, value: &ValueExpression) -> Option<Import<'a>> {
    match value {
        ValueExpression::Named { name, scope, .. } => {
            import_of(origin, name, *scope).or_else(|| {
                let value = declared_value(origin, name, (*scope)?)?;
                import_value(origin.deeper()?, value)
            })
        }
        ValueExpression::Call(start, end) => required(origin, *start, *end),
        ValueExpression::Member(base, key) => Some(import_value(origin, base)?.member(key)),
        _ => None,
    }
}
