mod expr;
pub(in crate::statements) use expr::arg_expr;
use expr::{span_position, walk_expr};

mod dml;

use super::super::predicates::base_table;
use super::super::SqlStarProjectionFact;
use crate::idents::{ident_key, object_name_identity, relation_part_key, relation_suffix_key};
use crate::star_projection::{classify_qualified_wildcard, QualifiedWildcardTarget};
use sqlparser::ast::{ObjectName, Select, SelectItem, Spanned, TableFactor, TableWithJoins};

pub(super) fn returning(
    sql: &str,
    statement: &sqlparser::ast::Statement,
) -> Vec<SqlStarProjectionFact> {
    dml::returning(sql, statement)
}

#[derive(Clone)]
struct BaseRel {
    table: String,
    alias: Option<String>,
}

pub(super) fn collect(
    select: &Select,
    ctes: &[String],
    line: usize,
    narrowed: bool,
) -> Vec<SqlStarProjectionFact> {
    let rels = base_relations(&select.from, ctes);
    let mut out = Vec::new();
    for item in crate::star_projection::visible_items(select, narrowed) {
        collect_items(std::slice::from_ref(item), &rels, (line, 1), &mut out);
    }
    out
}

fn collect_items(
    items: &[SelectItem],
    rels: &[BaseRel],
    position: (usize, usize),
    out: &mut Vec<SqlStarProjectionFact>,
) {
    for item in items {
        let position = span_position(item.span(), position);
        match item {
            SelectItem::Wildcard(_) => {
                for rel in rels {
                    push(out, &rel.table, false, None, position);
                }
            }
            SelectItem::QualifiedWildcard(kind, _) => match classify_qualified_wildcard(kind) {
                QualifiedWildcardTarget::ObjectName(name) => {
                    record_qualified(rels, name, None, position, out);
                }
                QualifiedWildcardTarget::ParenthesizedIdent(ident) => {
                    record_qualified(
                        rels,
                        &ObjectName::from(vec![ident.clone()]),
                        None,
                        position,
                        out,
                    );
                }
                QualifiedWildcardTarget::FixedRow(expr)
                | QualifiedWildcardTarget::OtherExpr(expr) => walk_expr(expr, rels, position, out),
            },
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. } => walk_expr(expr, rels, position, out),
        }
    }
}

fn base_relations(from: &[TableWithJoins], ctes: &[String]) -> Vec<BaseRel> {
    let mut rels = Vec::new();
    for table in from {
        push_factor(&table.relation, ctes, &mut rels);
        for join in &table.joins {
            push_factor(&join.relation, ctes, &mut rels);
        }
    }
    rels
}

fn push_factor(factor: &TableFactor, ctes: &[String], rels: &mut Vec<BaseRel>) {
    match factor {
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            let Some(_) = base_table(name, ctes) else {
                return;
            };
            let table = object_name_identity(name);
            if table.is_empty() {
                return;
            }
            rels.push(BaseRel {
                table,
                alias: alias
                    .as_ref()
                    .map(|alias| relation_part_key(&ident_key(&alias.name))),
            });
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            rels.extend(base_relations(std::slice::from_ref(table_with_joins), ctes));
        }
        _ => {}
    }
}

fn record_qualified(
    rels: &[BaseRel],
    name: &ObjectName,
    within_function: Option<String>,
    position: (usize, usize),
    out: &mut Vec<SqlStarProjectionFact>,
) {
    let Some(rel) = resolve(rels, name) else {
        return;
    };
    push(out, &rel.table, true, within_function, position);
}

fn resolve<'a>(rels: &'a [BaseRel], name: &ObjectName) -> Option<&'a BaseRel> {
    let ident = object_name_identity(name);
    if ident.is_empty() {
        return None;
    }
    rels.iter()
        .find(|rel| rel.alias.as_deref() == Some(ident.as_str()))
        .or_else(|| {
            rels.iter().find(|rel| {
                rel.alias.is_none()
                    && (rel.table == ident || relation_suffix_key(&rel.table) == ident.as_str())
            })
        })
}

fn push(
    out: &mut Vec<SqlStarProjectionFact>,
    relation: &str,
    qualified: bool,
    within_function: Option<String>,
    (line, column): (usize, usize),
) {
    out.push(SqlStarProjectionFact {
        relation: relation.to_string(),
        qualified,
        within_function,
        line,
        column: column.max(1),
    });
}

#[cfg(test)]
mod tests;
