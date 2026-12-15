pub(super) use super::exprs::walk_expr_stars;
use super::types::FragmentStarKind;
use super::{row_wildcard, FragmentStar, Rel, Scope, SYNTHETIC_TARGET};
use no_mistakes_postgres_sql::idents::{object_name_identity, relation_suffix_key};
use no_mistakes_postgres_sql::star_projection::{narrows_projection, visible_items};
use sqlparser::ast::{ObjectName, Select, SelectItem, Spanned};

pub(super) fn collect_select_items(
    select: &Select,
    narrowed: bool,
    rels: &[Rel],
    scope: Scope<'_>,
    out: &mut Vec<FragmentStar>,
) {
    let narrow_outer = narrows_projection(select, narrowed);
    for item in visible_items(select, narrowed) {
        collect_items(
            std::slice::from_ref(item),
            rels,
            scope,
            false,
            narrow_outer,
            out,
        );
    }
}

pub(super) fn collect_items(
    items: &[SelectItem],
    rels: &[Rel],
    scope: Scope<'_>,
    returning: bool,
    narrow_outer: bool,
    out: &mut Vec<FragmentStar>,
) {
    for item in items {
        let pos = super::types::span_pos(item.span().start, (1, 1));
        match item {
            SelectItem::Wildcard(_) => emit_bare(rels, returning, None, pos, out),
            SelectItem::QualifiedWildcard(kind, _) => {
                row_wildcard::collect_qualified(
                    kind,
                    rels,
                    scope,
                    returning,
                    narrow_outer,
                    pos,
                    out,
                );
            }
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. } => {
                walk_expr_stars(expr, rels, scope, returning, None, pos, out);
            }
        }
    }
}

pub(super) fn emit_bare(
    rels: &[Rel],
    returning: bool,
    func: Option<String>,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    if rels.is_empty() {
        out.push(FragmentStar {
            returning,
            physical_target: false,
            qualifier: None,
            relation: None,
            within_function: func,
            line: pos.0,
            column: pos.1,
            kind: FragmentStarKind::Relation,
        });
        return;
    }
    for rel in rels {
        if !rel.is_local_derived {
            out.push(FragmentStar {
                returning,
                physical_target: rel.physical_target,
                qualifier: None,
                relation: (rel.table != SYNTHETIC_TARGET).then(|| rel.table.clone()),
                within_function: func.clone(),
                line: pos.0,
                column: pos.1,
                kind: FragmentStarKind::Relation,
            });
        }
    }
}

pub(super) fn emit_qualified(
    rels: &[Rel],
    outer_rels: &[Rel],
    name: &ObjectName,
    returning: bool,
    func: Option<String>,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    let multi_part = name.0.len() > 1;
    let ident = object_name_identity(name);
    if ident.is_empty() {
        return;
    }
    if resolve_in(rels, &ident, multi_part, returning, &func, pos, out)
        || outer_rels
            .chunk_by(|a, b| a.depth == b.depth)
            .any(|level| resolve_in(level, &ident, multi_part, returning, &func, pos, out))
    {
        return;
    }
    out.push(FragmentStar {
        returning,
        physical_target: false,
        qualifier: Some(object_name_identity(name)),
        relation: None,
        within_function: func,
        line: pos.0,
        column: pos.1,
        kind: FragmentStarKind::Relation,
    });
}

fn resolve_in(
    rels: &[Rel],
    ident: &str,
    multi_part: bool,
    returning: bool,
    func: &Option<String>,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) -> bool {
    let found = if multi_part {
        rels.iter()
            .find(|rel| !rel.hidden_by_join_alias && rel.alias.is_none() && rel.table == ident)
    } else {
        rels.iter()
            .find(|rel| !rel.hidden_by_join_alias && rel.alias.as_deref() == Some(ident))
            .or_else(|| {
                rels.iter().find(|rel| {
                    !rel.hidden_by_join_alias
                        && rel.alias.is_none()
                        && (rel.table == ident || relation_suffix_key(&rel.table) == ident)
                })
            })
    };
    if let Some(rel) = found {
        if !rel.is_local_derived {
            out.push(FragmentStar {
                returning,
                physical_target: rel.physical_target,
                qualifier: Some(ident.to_string()),
                relation: (rel.table != SYNTHETIC_TARGET).then(|| rel.table.clone()),
                within_function: func.clone(),
                line: pos.0,
                column: pos.1,
                kind: FragmentStarKind::Relation,
            });
        }
        return true;
    }
    if multi_part {
        return false;
    }
    let joined: Vec<_> = rels
        .iter()
        .filter(|rel| rel.join_aliases.iter().any(|a| a == ident))
        .collect();
    if !joined.is_empty() {
        for rel in joined {
            if !rel.is_local_derived {
                out.push(FragmentStar {
                    returning,
                    physical_target: rel.physical_target,
                    qualifier: Some(ident.to_string()),
                    relation: (rel.table != SYNTHETIC_TARGET).then(|| rel.table.clone()),
                    within_function: func.clone(),
                    line: pos.0,
                    column: pos.1,
                    kind: FragmentStarKind::Relation,
                });
            }
        }
        return true;
    }
    false
}
