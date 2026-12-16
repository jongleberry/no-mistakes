use super::items::{emit_qualified, walk_expr_stars};
use super::types::{FragmentScopeLevel, FragmentStar, FragmentStarKind, Rel, Scope};
use super::SYNTHETIC_TARGET;
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_postgres_sql::star_projection::{
    classify_qualified_wildcard, QualifiedWildcardTarget,
};
use no_mistakes_postgres_sql::statements::SqlStarColumnAliasedRelation;
use sqlparser::ast::{Expr, Ident, ObjectName};

pub(super) fn collect_qualified(
    kind: &sqlparser::ast::SelectItemQualifiedWildcardKind,
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    narrow_outer: bool,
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
            push_static_cast(
                expr,
                type_name,
                rels,
                scope,
                (returning, narrow_outer),
                pos,
                out,
            );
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
    let ident_norm = ident_key(ident);
    let (scope_levels, needs_ctx_fallback) = collect_scope_levels(rels, scope.outer_rels);
    if out.len() > before {
        for star in &mut out[before..] {
            star.kind = FragmentStarKind::ParenthesizedIdent {
                ident: ident_norm.clone(),
                scope_levels: scope_levels.clone(),
                matched_local_non_base: false,
                needs_ctx_fallback,
            };
        }
        return;
    }
    out.push(FragmentStar {
        returning,
        physical_target: false,
        qualifier: Some(ident_norm.clone()),
        relation: None,
        within_function: None,
        line: pos.0,
        column: pos.1,
        kind: FragmentStarKind::ParenthesizedIdent {
            ident: ident_norm,
            scope_levels,
            matched_local_non_base: true,
            needs_ctx_fallback,
        },
    });
}

pub(super) fn push_static_cast(
    expr: &Expr,
    type_name: &ObjectName,
    rels: &[Rel],
    scope: Scope<'_>,
    (returning, narrow_outer): (bool, bool),
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    walk_expr_stars(expr, rels, scope, returning, None, pos, out);
    if !narrow_outer {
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

fn collect_scope_levels(rels: &[Rel], outer_rels: &[Rel]) -> (Vec<FragmentScopeLevel>, bool) {
    let needs_ctx_fallback = rels.is_empty() || rels.iter().any(|r| r.table == SYNTHETIC_TARGET);
    let mut levels = Vec::new();
    let local = build_scope_level(rels);
    if !local.is_empty() {
        levels.push(local);
    }
    for group in outer_rels.chunk_by(|a, b| a.depth == b.depth) {
        let level = build_scope_level(group);
        if !level.is_empty() {
            levels.push(level);
        }
    }
    (levels, needs_ctx_fallback)
}

fn build_scope_level(rels: &[Rel]) -> FragmentScopeLevel {
    let mut level = FragmentScopeLevel::default();
    for rel in rels {
        if rel.table == SYNTHETIC_TARGET {
            continue;
        }
        if rel.has_column_aliases && !rel.is_local_derived && !rel.table.is_empty() {
            level
                .column_aliased_relations
                .push(SqlStarColumnAliasedRelation {
                    relation: rel.table.clone(),
                    column_aliases: rel.explicit_columns.clone(),
                });
        } else {
            level
                .explicit_columns
                .extend(rel.explicit_columns.iter().cloned());
        }
        if rel.is_opaque {
            level.has_opaque = true;
        } else if !rel.is_local_derived
            && !rel.has_column_aliases
            && !rel.table.is_empty()
            && !level
                .relations
                .iter()
                .any(|existing| existing == &rel.table)
        {
            level.relations.push(rel.table.clone());
        }
    }
    level
}
