//! A module-level list of objects and records other modules export, whole or
//! field by field. The rows are known only once those imports are.
use super::imported::ImportedLiterals;
use super::{unwrap_ts_wrappers, BindingPattern, Expression, Program, Statement};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::ObjectPropertyKind;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) enum Record {
    /// `IMPORTED`.
    Whole(String),
    /// `{ key: 'text', other: IMPORTED.field }`.
    Fields(Vec<(String, Field)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) enum Field {
    Text(String),
    Of(String, String),
}

impl Record {
    /// The imported records this row is built from.
    pub(in crate::embedded::walk) fn imports(&self) -> Vec<&str> {
        match self {
            Self::Whole(name) => vec![name],
            Self::Fields(fields) => fields
                .iter()
                .filter_map(|(_, field)| match field {
                    Field::Of(name, _) => Some(name.as_str()),
                    Field::Text(_) => None,
                })
                .collect(),
        }
    }

    /// The fields of this row that are known. A literal always is; one that
    /// waits on an import that does not resolve is left out.
    pub(super) fn row(&self, imports: &ImportedLiterals) -> BTreeMap<String, String> {
        let record = |name: &str| imports.finds.get(name)?.first();
        match self {
            Self::Whole(name) => record(name).cloned().unwrap_or_default(),
            Self::Fields(fields) => fields
                .iter()
                .filter_map(|(key, field)| {
                    let value = match field {
                        Field::Text(text) => text,
                        Field::Of(name, field) => record(name)?.get(field)?,
                    };
                    Some((key.clone(), value.clone()))
                })
                .collect(),
        }
    }

    /// `true` when this row may hold `key` but its value is not known.
    pub(super) fn hides(&self, key: &str, imports: &ImportedLiterals) -> bool {
        let row = self.row(imports);
        match self {
            Self::Whole(name) => !imports.finds.contains_key(name),
            Self::Fields(fields) => {
                !row.contains_key(key) && fields.iter().any(|(declared, _)| declared == key)
            }
        }
    }
}

fn record(element: &Expression<'_>, imports: &FxHashSet<String>) -> Option<Record> {
    let imported = |expr: &Expression<'_>| match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) if imports.contains(id.name.as_str()) => {
            Some(id.name.to_string())
        }
        _ => None,
    };
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(element) else {
        return imported(element).map(Record::Whole);
    };
    let fields = object
        .properties
        .iter()
        .map(|property| {
            let ObjectPropertyKind::ObjectProperty(prop) = property else {
                return None;
            };
            let key = super::cooked_property_key_name(&prop.key)?;
            if prop.key.is_computed() || key == "__proto__" {
                return None;
            }
            let value = match unwrap_ts_wrappers(&prop.value) {
                Expression::StringLiteral(text) => Field::Text(text.value.as_str()?.to_owned()),
                Expression::StaticMemberExpression(member) if !member.optional => {
                    Field::Of(imported(&member.object)?, member.property.name.to_string())
                }
                _ => return None,
            };
            Some((key.into_owned(), value))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Record::Fields(fields))
}

/// Every unwritten top-level `const` array of objects and imported records with
/// at least one imported row.
pub(super) fn collect(
    program: &Program<'_>,
    imports: &FxHashSet<String>,
    unsafe_names: &FxHashSet<String>,
) -> FxHashMap<String, Vec<Record>> {
    program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::VariableDeclaration(v) if v.kind.is_const() => Some(&v.declarations),
            _ => None,
        })
        .flatten()
        .filter_map(|item| {
            let BindingPattern::BindingIdentifier(name) = &item.id else {
                return None;
            };
            let Expression::ArrayExpression(array) = unwrap_ts_wrappers(item.init.as_ref()?) else {
                return None;
            };
            if item.type_annotation.is_some() || unsafe_names.contains(name.name.as_str()) {
                return None;
            }
            let rows = array
                .elements
                .iter()
                .map(|element| record(element.as_expression()?, imports))
                .collect::<Option<Vec<_>>>()?;
            // A list with no imported row closes like any local list.
            let imported = rows.iter().any(|row| !row.imports().is_empty());
            (imported && rows.len() <= 64).then(|| (name.name.to_string(), rows))
        })
        .collect()
}
