//! A cast matches a partial-index literal only when the value cannot change.
use super::{shape::Lit, SqlBoundItem};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::catalog_object_name;
use sqlparser::ast::{
    BinaryOperator, CastKind, CharLengthUnits, CharacterLength, DataType, Expr, ObjectName,
};

pub(super) fn preserves(data_type: &DataType, lit: &Lit, catalog: &SchemaCatalog) -> bool {
    match data_type {
        DataType::Array(_) => false,
        DataType::Text => matches!(lit, Lit::Str(_)),
        DataType::Boolean => matches!(lit, Lit::Bool(_)),
        DataType::Varchar(length)
        | DataType::CharacterVarying(length)
        | DataType::Nvarchar(length)
        | DataType::CharVarying(length) => string_fits(lit, length),
        DataType::Custom(name, modifiers) if modifiers.is_empty() => enum_label(name, lit, catalog),
        _ => false,
    }
}

fn string_fits(lit: &Lit, length: &Option<CharacterLength>) -> bool {
    let Lit::Str(text) = lit else {
        return false;
    };
    let Some(limit) = character_limit(length) else {
        return false;
    };
    text.chars().count() as u64 <= limit
}

fn character_limit(length: &Option<CharacterLength>) -> Option<u64> {
    match length {
        None => Some(u64::MAX),
        Some(CharacterLength::Max) => Some(u64::MAX),
        Some(CharacterLength::IntegerLength {
            length,
            unit: None | Some(CharLengthUnits::Characters),
        }) => Some(*length),
        Some(CharacterLength::IntegerLength {
            unit: Some(CharLengthUnits::Octets),
            ..
        }) => None,
    }
}

fn enum_label(name: &ObjectName, lit: &Lit, catalog: &SchemaCatalog) -> bool {
    let Lit::Str(text) = lit else {
        return false;
    };
    catalog_object_name(name)
        .as_deref()
        .and_then(|name| catalog.enum_type(name))
        .is_some_and(|enum_type| enum_type.values.iter().any(|label| label == text))
}

// The general atom matcher removes value-preserving casts. Here they
// select the operator, so only an identical, explicitly typed equality
// in this branch of the query can establish the index predicate.
pub(super) fn exact_text_equality(
    predicates: &[Expr],
    item: &SqlBoundItem,
    alternative: usize,
) -> bool {
    let [required] = predicates else { return false };
    let Some(operands) = text_operands(required) else {
        return false;
    };
    let branch = item
        .alternative_predicates
        .get(alternative)
        .into_iter()
        .flatten();
    item.pg_catalog_first
        && item
            .predicate_conjuncts
            .iter()
            .chain(branch)
            .any(|expr| text_operands(expr) == Some(operands))
}

fn text_operands(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    } = expr
    else {
        return None;
    };
    Some((text_operand(left)?, text_operand(right)?))
}

fn text_operand(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr,
            data_type: DataType::Text,
            format: None,
        } => Some(expr),
        _ => None,
    }
}

#[cfg(test)]
#[path = "casts_tests.rs"]
mod casts_tests;
