use crate::idents::{ident_key, implicit_output_label, object_name_ident, unwrap_expr};
use sqlparser::ast::{
    Expr, ObjectName, ObjectNamePart, OrderBy, OrderByKind, Select, SelectItem, TableAlias,
};
use std::collections::BTreeMap;

pub(super) struct RelationRef {
    qualifier: String,
    schema: Option<String>,
    aliased: bool,
}

impl RelationRef {
    pub(super) fn from_table(name: &ObjectName, alias: Option<&TableAlias>) -> Self {
        let table = object_name_ident(name).map(ident_key).unwrap_or_default();
        let schema = (alias.is_none() && name.0.len() >= 2)
            .then(|| match &name.0[name.0.len() - 2] {
                ObjectNamePart::Identifier(ident) => Some(ident_key(ident)),
                _ => None,
            })
            .flatten();
        Self {
            qualifier: alias.map_or(table, |a| ident_key(&a.name)),
            schema,
            aliased: alias.is_some(),
        }
    }
}

#[derive(Clone)]
pub(super) enum CollectedCol {
    Qualified(String),
    Unqualified(String),
}

pub(super) fn classify_column(
    expr: &Expr,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
) -> Option<CollectedCol> {
    match unwrap_expr(expr) {
        Expr::Identifier(_) => {
            super::super::conjuncts::column(expr, &[], recovered_placeholder_positions).map(|col| {
                if allow_bare {
                    CollectedCol::Qualified(col)
                } else {
                    CollectedCol::Unqualified(col)
                }
            })
        }
        Expr::CompoundIdentifier(parts) => {
            let matches = match parts.as_slice() {
                [qual, _] => ident_key(qual) == rel.qualifier,
                [schema, qual, _] => {
                    !rel.aliased
                        && rel.schema.as_deref() == Some(ident_key(schema).as_str())
                        && ident_key(qual) == rel.qualifier
                }
                _ => false,
            };
            matches
                .then(|| {
                    parts
                        .last()
                        .map(|col| CollectedCol::Qualified(ident_key(col)))
                })
                .flatten()
        }
        _ => None,
    }
}

pub(super) fn collect_order_columns(
    order: &OrderBy,
    select: &Select,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    order_columns: &mut Vec<String>,
    unqualified: &mut Vec<String>,
) {
    let OrderByKind::Expressions(expressions) = &order.kind else {
        return;
    };
    let aliases: BTreeMap<String, Option<CollectedCol>> = select
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::ExprWithAlias { expr, alias } => Some((
                ident_key(alias),
                classify_column(expr, rel, allow_bare, recovered_placeholder_positions),
            )),
            SelectItem::UnnamedExpr(expr) => implicit_output_label(expr).map(|label| {
                (
                    label,
                    classify_column(expr, rel, allow_bare, recovered_placeholder_positions),
                )
            }),
            _ => None,
        })
        .collect();
    for expression in expressions {
        let collected = match &expression.expr {
            Expr::Identifier(ident) => match aliases.get(&ident_key(ident)) {
                Some(underlying) => underlying.clone(),
                None => classify_column(
                    &expression.expr,
                    rel,
                    allow_bare,
                    recovered_placeholder_positions,
                ),
            },
            other => classify_column(other, rel, allow_bare, recovered_placeholder_positions),
        };
        match collected {
            Some(CollectedCol::Qualified(col)) => order_columns.push(col),
            Some(CollectedCol::Unqualified(col)) => unqualified.push(col),
            None => {}
        }
    }
}
