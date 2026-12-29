//! The module, and the export of it, that a value names.
use super::super::resolve_import::static_import;
use super::bound::declared_value;
use super::judge::Origin;
use super::TableScope;
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;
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
    if let Some((specifier, export)) = static_import(origin.ts, name, binding) {
        return Some(Import {
            specifier,
            export: export.map(str::to_string),
            kind: ImportKind::Static,
        });
    }
    if !matches!(binding, None | Some(0)) {
        return None;
    }
    origin
        .ts
        .table_calls
        .import_equals
        .get(name)
        .map(|specifier| Import::required(specifier))
}

/// The module that the call at one place loads, when it is `require(..)`.
pub(super) fn required(origin: Origin<'_>, start: u32, end: u32) -> Option<Import<'_>> {
    let modules = &origin.ts.table_calls.required;
    modules
        .get(&(start, end))
        .map(|specifier| Import::required(specifier))
}

/// What `value` names, through `const` names of the same file.
pub(super) fn import_value<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    value: &ValueExpression,
) -> Option<Import<'a>> {
    match value {
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => import_of(origin, name, *binding).or_else(|| {
            let value = declared_value(scope, origin, name, (*binding)?)?;
            import_value(scope, origin.deeper()?, value)
        }),
        ValueExpression::Call(start, end) => required(origin, *start, *end),
        ValueExpression::Member(base, key) => Some(import_value(scope, origin, base)?.member(key)),
        _ => None,
    }
}
