mod expr;
pub(in crate::statements) use expr::arg_expr;
use expr::{span_position, walk_expr};

mod dml;
mod scope;

use super::super::{SqlStarProjectionFact, SqlStarTargetKind};
use crate::idents::{ident_key, object_name_identity, relation_part_key, relation_suffix_key};
use crate::star_projection::{classify_qualified_wildcard, QualifiedWildcardTarget};
use scope::StarScope;
use sqlparser::ast::{ObjectName, Select, SelectItem, Spanned};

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
    has_column_aliases: bool,
}

pub(super) fn collect(
    select: &Select,
    ctes: &[String],
    line: usize,
    narrowed: bool,
) -> Vec<SqlStarProjectionFact> {
    let scope = StarScope::from_from(&select.from, ctes);
    let narrow_outer = crate::star_projection::narrows_projection(select, narrowed);
    let mut out = Vec::new();
    for item in crate::star_projection::visible_items(select, narrowed) {
        collect_items(
            std::slice::from_ref(item),
            &scope,
            (line, 1),
            narrow_outer,
            &mut out,
        );
    }
    out
}

fn collect_items(
    items: &[SelectItem],
    scope: &StarScope,
    position: (usize, usize),
    narrow_outer: bool,
    out: &mut Vec<SqlStarProjectionFact>,
) {
    for item in items {
        let position = span_position(item.span(), position);
        match item {
            SelectItem::Wildcard(_) => {
                for rel in &scope.rels {
                    push(
                        out,
                        &rel.table,
                        false,
                        None,
                        position,
                        SqlStarTargetKind::Relation,
                    );
                }
            }
            SelectItem::QualifiedWildcard(kind, _) => match classify_qualified_wildcard(kind) {
                QualifiedWildcardTarget::ObjectName(name) => {
                    record_qualified(&scope.rels, name, None, position, out);
                }
                QualifiedWildcardTarget::ParenthesizedIdent(ident) => {
                    let ident_norm = ident_key(ident);
                    let key = relation_part_key(&ident_norm);
                    let matched = resolve(&scope.rels, &ObjectName::from(vec![ident.clone()]));
                    let matched_local_non_base =
                        matched.is_none() && scope.local_non_base_names.iter().any(|n| n == &key);
                    push(
                        out,
                        matched.map_or("", |rel| rel.table.as_str()),
                        true,
                        None,
                        position,
                        SqlStarTargetKind::ParenthesizedIdent {
                            ident: ident_norm,
                            scope_relations: scope.relation_names(),
                            scope_explicit_columns: scope.explicit_columns.clone(),
                            has_opaque_scope_relation: scope.has_opaque_relation,
                            matched_local_non_base,
                        },
                    );
                }
                QualifiedWildcardTarget::StaticCast { expr, type_name } => {
                    walk_expr(expr, &scope.rels, position, out);
                    if !narrow_outer {
                        let rel = object_name_identity(type_name);
                        push(
                            out,
                            &rel,
                            false,
                            None,
                            position,
                            SqlStarTargetKind::StaticCast,
                        );
                    }
                }
                QualifiedWildcardTarget::FixedRow(expr) => {
                    walk_expr(expr, &scope.rels, position, out);
                }
                QualifiedWildcardTarget::OtherExpr(expr) => {
                    walk_expr(expr, &scope.rels, position, out);
                    push(
                        out,
                        "",
                        false,
                        None,
                        position,
                        SqlStarTargetKind::UnrecognizedExpr,
                    );
                }
            },
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. } => {
                walk_expr(expr, &scope.rels, position, out)
            }
        }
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
    push(
        out,
        &rel.table,
        true,
        within_function,
        position,
        SqlStarTargetKind::Relation,
    );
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
    target_kind: SqlStarTargetKind,
) {
    out.push(SqlStarProjectionFact {
        relation: relation.to_string(),
        qualified,
        within_function,
        line,
        column: column.max(1),
        target_kind,
    });
}

#[cfg(test)]
mod tests;
