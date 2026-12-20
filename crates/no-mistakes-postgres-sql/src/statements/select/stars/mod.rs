mod expr;
pub(in crate::statements) use expr::arg_expr;
use expr::{span_position, walk_expr};

mod dml;
mod scope;

use super::super::{SqlStarProjectionFact, SqlStarTargetKind};
use crate::idents::{ident_key, object_name_identity, relation_suffix_key};
use crate::star_projection::{classify_qualified_wildcard, QualifiedWildcardTarget};
use scope::BaseRel;
pub(in crate::statements) use scope::StarScope;
use sqlparser::ast::{ObjectName, Select, SelectItem, Spanned};

pub(super) fn returning(
    sql: &str,
    statement: &sqlparser::ast::Statement,
) -> Vec<SqlStarProjectionFact> {
    dml::returning(sql, statement)
}

pub(super) fn collect_with_scope(
    select: &Select,
    scope: &StarScope,
    outer_scopes: &[StarScope],
    line: usize,
    narrowed: bool,
) -> Vec<SqlStarProjectionFact> {
    let narrow_outer = crate::star_projection::narrows_projection(select, narrowed);
    let mut out = Vec::new();
    for item in crate::star_projection::visible_items(select, narrowed) {
        collect_items(
            std::slice::from_ref(item),
            scope,
            outer_scopes,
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
    outer_scopes: &[StarScope],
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
                    let (relation, matched_local_non_base) =
                        StarScope::resolve_parenthesized(ident, scope, outer_scopes);
                    let scope_levels = std::iter::once(scope)
                        .chain(outer_scopes.iter())
                        .map(StarScope::to_level)
                        .filter(|level| !level.is_empty())
                        .collect();
                    push(
                        out,
                        relation,
                        true,
                        None,
                        position,
                        SqlStarTargetKind::ParenthesizedIdent {
                            ident: ident_key(ident),
                            scope_levels,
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
                walk_expr(expr, &scope.rels, position, out);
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
        .find(|rel| !rel.hidden_by_join_alias && rel.alias.as_deref() == Some(ident.as_str()))
        .or_else(|| {
            rels.iter().find(|rel| {
                !rel.hidden_by_join_alias
                    && rel.alias.is_none()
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
