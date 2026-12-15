use super::items::{emit_qualified, walk_expr_stars};
use super::types::{FragmentStar, FragmentStarKind, Rel, Scope};
use super::SYNTHETIC_TARGET;
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_postgres_sql::star_projection::{
    classify_qualified_wildcard, QualifiedWildcardTarget,
};
use sqlparser::ast::{Expr, Ident, ObjectName};

pub(super) fn collect_qualified(
    kind: &sqlparser::ast::SelectItemQualifiedWildcardKind,
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    match classify_qualified_wildcard(kind) {
        QualifiedWildcardTarget::ObjectName(name) => {
            emit_qualified(rels, scope.outer_rels, name, returning, None, pos, out);
        }
        QualifiedWildcardTarget::ParenthesizedIdent(ident) => {
            push_parenthesized(ident, rels, scope, returning, pos, out);
        }
        QualifiedWildcardTarget::StaticCast { expr, type_name } => {
            push_static_cast(expr, type_name, rels, scope, returning, pos, out);
        }
        QualifiedWildcardTarget::FixedRow(expr) => {
            walk_expr_stars(expr, rels, scope, returning, None, pos, out);
        }
        QualifiedWildcardTarget::OtherExpr(expr) => {
            push_unrecognized(expr, rels, scope, returning, pos, out);
        }
    }
}

pub(super) fn push_parenthesized(
    ident: &Ident,
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    let before = out.len();
    let name = ObjectName::from(vec![ident.clone()]);
    emit_qualified(rels, scope.outer_rels, &name, returning, None, pos, out);
    let (scope_relations, has_opaque) = collect_scope(rels, scope.outer_rels);
    if out.len() > before {
        for star in &mut out[before..] {
            star.kind = FragmentStarKind::ParenthesizedIdent {
                ident: ident_key(ident),
                scope_relations: scope_relations.clone(),
                has_opaque_scope_relation: has_opaque,
            };
        }
        return;
    }
    if scope_relations.is_empty() && !has_opaque {
        return;
    }
    out.push(FragmentStar {
        returning,
        physical_target: false,
        qualifier: Some(ident_key(ident)),
        relation: None,
        within_function: None,
        line: pos.0,
        column: pos.1,
        kind: FragmentStarKind::ParenthesizedIdent {
            ident: ident_key(ident),
            scope_relations,
            has_opaque_scope_relation: has_opaque,
        },
    });
}

pub(super) fn push_static_cast(
    expr: &Expr,
    type_name: &ObjectName,
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    walk_expr_stars(expr, rels, scope, returning, None, pos, out);
    out.push(FragmentStar {
        returning,
        physical_target: true,
        qualifier: None,
        relation: Some(no_mistakes_postgres_sql::idents::object_name_identity(
            type_name,
        )),
        within_function: None,
        line: pos.0,
        column: pos.1,
        kind: FragmentStarKind::StaticCast,
    });
}

pub(super) fn push_unrecognized(
    expr: &Expr,
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    walk_expr_stars(expr, rels, scope, returning, None, pos, out);
    out.push(FragmentStar {
        returning,
        physical_target: false,
        qualifier: None,
        relation: None,
        within_function: None,
        line: pos.0,
        column: pos.1,
        kind: FragmentStarKind::UnrecognizedExpr,
    });
}

fn collect_scope(rels: &[Rel], outer_rels: &[Rel]) -> (Vec<String>, bool) {
    let mut relations = Vec::new();
    let mut has_opaque = false;
    for rel in rels.iter().chain(outer_rels.iter()) {
        if rel.is_local_derived || rel.table == SYNTHETIC_TARGET {
            has_opaque = true;
        } else if !relations.iter().any(|existing| existing == &rel.table) {
            relations.push(rel.table.clone());
        }
    }
    (relations, has_opaque)
}
