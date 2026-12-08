use crate::idents::{
    ident_key, implicit_output_label, object_name_ident, relation_part_key, unwrap_expr,
};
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
    SchemaQualified(String, String),
}

pub(super) struct SweepTargets<'a> {
    pub(super) qualified: &'a mut Vec<String>,
    pub(super) unqualified: &'a mut Vec<String>,
    pub(super) schema_qualified: &'a mut Vec<(String, String)>,
    pub(super) opaque: &'a mut Vec<String>,
}

impl SweepTargets<'_> {
    pub(super) fn push(&mut self, col: Option<CollectedCol>) {
        match col {
            Some(CollectedCol::Qualified(c)) => self.qualified.push(c),
            Some(CollectedCol::Unqualified(c)) => self.unqualified.push(c),
            Some(CollectedCol::SchemaQualified(s, c)) => self.schema_qualified.push((s, c)),
            None => {}
        }
    }

    /// Record `expr` as a column when it is one; otherwise record every column of `rel` it
    /// wraps (a function, cast, or arithmetic) as opaque so the rule can abstain.
    pub(super) fn push_operand(
        &mut self,
        expr: &Expr,
        rel: &RelationRef,
        allow_bare: bool,
        recovered_placeholder_positions: &[(u32, u32)],
    ) {
        let col = classify_column(expr, rel, allow_bare, recovered_placeholder_positions);
        if col.is_none() {
            super::opaque::collect_opaque_columns(
                expr,
                rel,
                allow_bare,
                recovered_placeholder_positions,
                self.opaque,
            );
        }
        self.push(col);
    }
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
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [qual, col] if ident_key(qual) == rel.qualifier => {
                Some(CollectedCol::Qualified(ident_key(col)))
            }
            [schema, qual, col] if !rel.aliased && ident_key(qual) == rel.qualifier => {
                let schema_ident = ident_key(schema);
                match rel.schema.as_deref() {
                    Some(expected) if expected == schema_ident => {
                        Some(CollectedCol::Qualified(ident_key(col)))
                    }
                    None => Some(CollectedCol::SchemaQualified(
                        relation_part_key(&schema_ident),
                        ident_key(col),
                    )),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn collect_order_columns(
    order: &OrderBy,
    select: &Select,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    targets: &mut SweepTargets<'_>,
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
            other => {
                targets.push_operand(other, rel, allow_bare, recovered_placeholder_positions);
                continue;
            }
        };
        targets.push(collected);
    }
}
