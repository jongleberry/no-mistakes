//! What a type alias declares. A filtered list's alias names every member of
//! its source and the list itself may be written, so only a tuple answers.
use super::Module;
use crate::embedded::walk::closed_values::domains::export_trust::declared_literal_tuple;
use no_mistakes_ts_facts::syntax_helpers::{cooked_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectPropertyKind, TSLiteral, TSType, TSTypeQueryExprName};
use std::collections::{BTreeMap, BTreeSet};

/// Identifier expansion allows 64 string-union members (see `domains/types.rs`).
const IDENTIFIER_LIMIT: usize = 64;

fn inline_strings_limited(ty: &TSType<'_>, limit: usize) -> Option<Vec<String>> {
    let mut values = Vec::new();
    collect_inline_strings(ty, limit, &mut values)?;
    (!values.is_empty()).then_some(values)
}

fn collect_inline_strings(ty: &TSType<'_>, limit: usize, out: &mut Vec<String>) -> Option<()> {
    match ty {
        TSType::TSParenthesizedType(inner) => {
            collect_inline_strings(&inner.type_annotation, limit, out)
        }
        TSType::TSLiteralType(literal) => {
            let TSLiteral::StringLiteral(value) = &literal.literal else {
                return None;
            };
            let text = value.value.as_str()?;
            if !out.iter().any(|existing| existing == text) {
                out.push(text.to_owned());
                if out.len() > limit {
                    return None;
                }
            }
            Some(())
        }
        TSType::TSUnionType(union) => {
            for arm in &union.types {
                collect_inline_strings(arm, limit, out)?;
            }
            Some(())
        }
        _ => None,
    }
}

impl Module<'_, '_> {
    pub(super) fn alias(&self, source: &str, ty: &TSType<'_>) -> Option<Vec<String>> {
        if let Some(values) = inline_strings_limited(ty, IDENTIFIER_LIMIT) {
            return Some(values);
        }
        let TSType::TSIndexedAccessType(indexed) = ty else {
            return None;
        };
        if !matches!(indexed.index_type, TSType::TSNumberKeyword(_)) {
            return None;
        }
        let mut object = &indexed.object_type;
        while let TSType::TSParenthesizedType(inner) = object {
            object = &inner.type_annotation;
        }
        let TSType::TSTypeQuery(query) = object else {
            return None;
        };
        let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name else {
            return None;
        };
        let item = self.consts.get(name.name.as_str())?;
        if !declared_literal_tuple(item) {
            return None;
        }
        self.list(source, name.name.as_str())
    }

    /// Plain object rows of a top-level `[ { ... }, ... ] as const`.
    /// Callers check `literal_as_const`, so elements are literals or objects with
    /// non-computed string or primitive metadata properties.
    pub(super) fn object_rows(&self, name: &str) -> Option<Vec<BTreeMap<String, String>>> {
        let item = self.consts.get(name)?;
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(item.init.as_ref()?) else {
            return None;
        };
        let rows = array
            .elements
            .iter()
            .map(|element| row(element.as_expression()?))
            .collect::<Option<Vec<_>>>()?;
        (!rows.is_empty() && rows.len() <= IDENTIFIER_LIMIT).then_some(rows)
    }

    /// The rows of a top-level `{ key: { .. }, .. }`, one per distinct key.
    pub(super) fn catalog_rows(&self, name: &str) -> Option<Vec<BTreeMap<String, String>>> {
        let item = self.consts.get(name)?;
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(item.init.as_ref()?) else {
            return None;
        };
        let mut keys = BTreeSet::new();
        let mut rows = Vec::new();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = property else {
                return None;
            };
            let key = cooked_property_key_name(&prop.key)?;
            if prop.key.is_computed() || key == "__proto__" || !keys.insert(key.into_owned()) {
                return None;
            }
            rows.push(row(&prop.value)?);
        }
        (!rows.is_empty() && rows.len() <= IDENTIFIER_LIMIT).then_some(rows)
    }
}

/// The row key holding the truthiness of a field that is not a string.
pub(in crate::embedded::walk::closed_values::domains) fn truthiness_key(field: &str) -> String {
    format!("\u{1}{field}")
}

/// The string fields of one object literal whose other fields are primitives,
/// plus a `truthiness_key` entry for each of those other fields.
pub(super) fn row(value: &Expression<'_>) -> Option<BTreeMap<String, String>> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
        return None;
    };
    let mut row = BTreeMap::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = property else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        let key = cooked_property_key_name(&prop.key)?;
        if key == "__proto__" || key.is_empty() {
            return None;
        }
        if let Expression::StringLiteral(value) = unwrap_ts_wrappers(&prop.value) {
            row.insert(key.into_owned(), value.value.as_str()?.to_owned());
        } else if crate::embedded::walk::closed_values::domains::row::is_primitive_metadata(
            &prop.value,
        ) {
            row.remove(key.as_ref());
            row.insert(truthiness_key(&key), truthy(&prop.value).to_owned());
        } else {
            return None;
        }
    }
    (!row.is_empty()).then_some(row)
}

/// `""` for a falsy primitive literal, `"1"` for a truthy one.
fn truthy(value: &Expression<'_>) -> &'static str {
    let falsy = match unwrap_ts_wrappers(value) {
        Expression::BooleanLiteral(v) => !v.value,
        Expression::NumericLiteral(v) => v.value == 0.0,
        Expression::UnaryExpression(u) => return truthy(&u.argument),
        _ => true,
    };
    if falsy {
        ""
    } else {
        "1"
    }
}
