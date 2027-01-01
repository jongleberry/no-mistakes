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

/// The one primitive type every scalar member of `ty` names. Non-scalar
/// union members (a builder, for instance) do not count against it.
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
            for part in &union.types {
                if may_be_builder(part, builders) {
                    continue;
                }
                let part = scalar_type(part, builders)?;
                if found.is_some_and(|known| known != part) {
                    return None;
                }
                found = Some(part);
            }
            return found;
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

fn may_be_builder(ty: &TSType<'_>, builders: &HashSet<String>) -> bool {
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
