//! Primitive type knowledge retained from annotations and `typeof` tests.

use oxc_ast::ast::{TSType, TSTypeName};
use std::collections::HashSet;

/// One primitive type whose exact value is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    String,
    Number,
    Boolean,
    BigInt,
    Symbol,
}

impl ScalarType {
    pub fn type_name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::BigInt => "bigint",
            Self::Symbol => "symbol",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "string" => Self::String,
            "number" => Self::Number,
            "boolean" => Self::Boolean,
            "bigint" => Self::BigInt,
            "symbol" => Self::Symbol,
            _ => return None,
        })
    }
}

/// The one primitive type every non-builder scalar member of `ty` names.
/// Builder members are skipped; any other non-scalar member means `None`.
pub fn scalar_type(ty: &TSType<'_>, builders: &HashSet<String>) -> Option<ScalarType> {
    let one = match ty {
        TSType::TSStringKeyword(_) | TSType::TSTemplateLiteralType(_) => Some(ScalarType::String),
        TSType::TSNumberKeyword(_) => Some(ScalarType::Number),
        TSType::TSBooleanKeyword(_) => Some(ScalarType::Boolean),
        TSType::TSBigIntKeyword(_) => Some(ScalarType::BigInt),
        TSType::TSSymbolKeyword(_) => Some(ScalarType::Symbol),
        TSType::TSParenthesizedType(inner) => return scalar_type(&inner.type_annotation, builders),
        TSType::TSUnionType(union) => {
            let mut found = None;
            return union
                .types
                .iter()
                .all(|part| union_member(part, builders, &mut found))
                .then_some(found)
                .flatten();
        }
        TSType::TSTypeReference(reference)
            if matches!(
                &reference.type_name,
                TSTypeName::IdentifierReference(name) if builders.contains(name.name.as_str())
            ) =>
        {
            None
        }
        _ => None,
    };
    one
}

/// Adds one union member to the scalar type being collected. `false` when a
/// non-builder member is not that scalar type; builder members themselves skip.
fn union_member(
    ty: &TSType<'_>,
    builders: &HashSet<String>,
    found: &mut Option<ScalarType>,
) -> bool {
    if builder_member(ty, builders) {
        return true;
    }
    match ty {
        TSType::TSUnionType(union) => union
            .types
            .iter()
            .all(|part| union_member(part, builders, found)),
        TSType::TSParenthesizedType(inner) => union_member(&inner.type_annotation, builders, found),
        _ => {
            let Some(kind) = scalar_type(ty, builders) else {
                return false;
            };
            if found.is_some_and(|known| known != kind) {
                return false;
            }
            *found = Some(kind);
            true
        }
    }
}

/// Directly a builder type, through parentheses. A union recurses instead, so
/// its non-builder members still count.
fn builder_member(ty: &TSType<'_>, builders: &HashSet<String>) -> bool {
    match ty {
        TSType::TSParenthesizedType(inner) => builder_member(&inner.type_annotation, builders),
        TSType::TSTypeReference(reference) => matches!(
            &reference.type_name,
            TSTypeName::IdentifierReference(name) if builders.contains(name.name.as_str())
        ),
        _ => false,
    }
}

pub(super) fn may_be_builder(ty: &TSType<'_>, builders: &HashSet<String>) -> bool {
    match ty {
        TSType::TSUnionType(union) => union.types.iter().any(|ty| may_be_builder(ty, builders)),
        TSType::TSParenthesizedType(inner) => may_be_builder(&inner.type_annotation, builders),
        TSType::TSTypeReference(reference) => matches!(
            &reference.type_name,
            TSTypeName::IdentifierReference(name) if builders.contains(name.name.as_str())
        ),
        _ => false,
    }
}
