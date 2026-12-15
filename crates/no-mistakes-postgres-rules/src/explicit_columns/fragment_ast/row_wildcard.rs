use super::items::{emit_qualified, walk_expr_stars};
use super::types::{FragmentStar, FragmentStarKind, Rel, Scope};
use super::SYNTHETIC_TARGET;
use no_mistakes_postgres_sql::idents::{ident_key, relation_part_key, relation_suffix_key};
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
    let ident_norm = ident_key(ident);
    let key = relation_part_key(&ident_norm);
    let inner_matched = rels.iter().any(|r| {
        r.alias.as_deref() == Some(key.as_str())
            || (r.alias.is_none()
                && (r.table == key || relation_suffix_key(&r.table) == key.as_str()))
    });
    let outer_rels = if inner_matched {
        &[][..]
    } else {
        scope.outer_rels
    };
    let (scope_relations, explicit_columns, has_opaque, matched_local_non_base) =
        collect_scope(rels, outer_rels, &key);
    if out.len() > before {
        for star in &mut out[before..] {
            star.kind = FragmentStarKind::ParenthesizedIdent {
                ident: ident_norm.clone(),
                scope_relations: scope_relations.clone(),
                explicit_columns: explicit_columns.clone(),
                has_opaque_scope_relation: has_opaque,
                matched_local_non_base,
            };
        }
        return;
    }
    if scope_relations.is_empty()
        && explicit_columns.is_empty()
        && !has_opaque
        && !matched_local_non_base
    {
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
            scope_relations,
            explicit_columns,
            has_opaque_scope_relation: has_opaque,
            matched_local_non_base,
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

fn collect_scope(
    rels: &[Rel],
    outer_rels: &[Rel],
    key: &str,
) -> (Vec<String>, Vec<String>, bool, bool) {
    let mut relations = Vec::new();
    let mut explicit_columns = Vec::new();
    let mut has_opaque = false;
    let mut matched_local_non_base = false;
    for rel in rels.iter().chain(outer_rels.iter()) {
        explicit_columns.extend(rel.explicit_columns.iter().cloned());
        if rel.is_local_derived && rel.alias.as_deref() == Some(key) {
            matched_local_non_base = true;
        }
        if rel.is_opaque || rel.has_column_aliases || rel.table == SYNTHETIC_TARGET {
            has_opaque = true;
        } else if !rel.is_local_derived
            && !rel.table.is_empty()
            && !relations.iter().any(|existing| existing == &rel.table)
        {
            relations.push(rel.table.clone());
        }
    }
    (
        relations,
        explicit_columns,
        has_opaque,
        matched_local_non_base,
    )
}
