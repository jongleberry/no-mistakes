//! One export-use kind's literal shape.
use super::super::ImportKind;
use super::{ExportedLiterals, Module};
use crate::embedded::walk::closed_values::domains::export_trust::{
    declared_literal_tuple, literal_as_const, object_as_const,
};

pub(super) fn query_or_filter(
    module: &Module<'_, '_>,
    source: &str,
    name: &str,
    local: &str,
    kind: ImportKind,
) -> Option<Vec<String>> {
    if local != name {
        return None;
    }
    let item = module.consts.get(local)?;
    // A query names the declared type; a filter reads the values.
    if !literal_as_const(item) || kind == ImportKind::Query && !declared_literal_tuple(item) {
        return None;
    }
    module.list(source, local)
}

pub(super) fn find(
    module: &Module<'_, '_>,
    source: &str,
    name: &str,
    local: &str,
) -> Option<ExportedLiterals> {
    if local != name {
        return None;
    }
    let item = module.consts.get(local)?;
    if !literal_as_const(item) {
        return None;
    }
    if let Some(values) = module.list(source, local) {
        return (!values.is_empty()).then_some(ExportedLiterals::Values(values));
    }
    let rows = module.object_rows(local)?;
    (!rows.is_empty()).then_some(ExportedLiterals::Rows(rows))
}

pub(super) fn catalog(
    module: &Module<'_, '_>,
    name: &str,
    local: &str,
) -> Option<ExportedLiterals> {
    if local != name {
        return None;
    }
    let item = module.consts.get(local)?;
    if !object_as_const(item) {
        return None;
    }
    module.catalog_rows(local).map(ExportedLiterals::Rows)
}

/// One exported object literal. It need not be `as const`: every module that
/// could write it is checked.
pub(super) fn record(
    module: &Module<'_, '_>,
    name: &str,
    local: &str,
) -> Option<ExportedLiterals> {
    let item = module.consts.get(local)?;
    if local != name || item.type_annotation.is_some() {
        return None;
    }
    let row = super::declared::row(item.init.as_ref()?)?;
    Some(ExportedLiterals::Rows(vec![row]))
}
