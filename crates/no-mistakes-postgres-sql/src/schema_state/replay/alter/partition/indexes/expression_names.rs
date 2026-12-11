use crate::idents::{ident_key, unwrap_expr};
use crate::schema_state::pg_type::{array_element, format_function_type};
use crate::schema_state::SchemaIndex;
use sqlparser::ast::{AccessExpr, DataType, Expr, TrimWhereField};
use std::collections::BTreeSet;

fn index_column_name(expr: &Expr) -> Option<String> {
    suggested_name(expr).map(|(name, _)| name)
}

fn suggested_name(expr: &Expr) -> Option<(String, bool)> {
    let strong = match unwrap_expr(expr) {
        Expr::Identifier(ident) => ident_key(ident),
        Expr::CompoundIdentifier(parts) => ident_key(parts.last()?),
        Expr::Function(function) => ident_key(function.name.0.last()?.as_ident()?),
        Expr::Substring { shorthand, .. } => if *shorthand { "substr" } else { "substring" }.into(),
        Expr::Trim { trim_where, .. } => match trim_where {
            Some(TrimWhereField::Leading) => "ltrim",
            Some(TrimWhereField::Trailing) => "rtrim",
            Some(TrimWhereField::Both) | None => "btrim",
        }
        .into(),
        Expr::Cast {
            expr, data_type, ..
        } => {
            return strong_name(expr).or_else(|| Some((cast_type_name(data_type)?, false)));
        }
        Expr::Case { else_result, .. } => {
            return else_result
                .as_deref()
                .and_then(strong_name)
                .or_else(|| Some(("case".into(), false)));
        }
        Expr::Collate { expr, .. } => return suggested_name(expr),
        Expr::CompoundFieldAccess { root, access_chain } => {
            return access_chain
                .iter()
                .rev()
                .find_map(|access| match access {
                    AccessExpr::Dot(Expr::Identifier(field)) => Some((ident_key(field), true)),
                    _ => None,
                })
                .or_else(|| suggested_name(root));
        }
        Expr::Array(_) => "array".into(),
        Expr::Tuple(_) => "row".into(),
        _ => return None,
    };
    Some((strong, true))
}

fn strong_name(expr: &Expr) -> Option<(String, bool)> {
    suggested_name(expr).filter(|(_, strong)| *strong)
}

fn cast_type_name(data_type: &DataType) -> Option<String> {
    if let Some(element) = array_element(data_type) {
        return cast_type_name(element);
    }
    if let DataType::Custom(name, _) = data_type {
        return Some(ident_key(name.0.last()?.as_ident()?));
    }
    let formatted = format_function_type(data_type);
    Some(crate::schema_state::catalog_name_for_display_type(&formatted).to_owned())
}

pub(super) fn name_columns(index: &SchemaIndex) -> String {
    let mut taken = BTreeSet::new();
    index
        .keys
        .iter()
        .enumerate()
        .map(|(position, key)| {
            key.column
                .clone()
                .or_else(|| {
                    let expression = &index.ast.as_ref()?.columns.get(position)?.column.expr;
                    index_column_name(expression)
                })
                .unwrap_or_else(|| "expr".into())
        })
        .chain(index.include_columns.iter().cloned())
        .map(|base| {
            let name = crate::schema_state::replay::names::allocate_name(&base, |name| {
                taken.contains(name)
            });
            taken.insert(name.clone());
            name
        })
        .collect::<Vec<_>>()
        .join("_")
}
