use super::super::fragment_ast::types::{FragmentScopeLevel, FragmentStarKind};
use super::super::fragment_ast::FragmentStar;
use super::readers::read_qualified_name_backwards;
use super::token_scopes::{
    enclosing_function, is_cte_relation, is_known_cte_or_derived, resolve_qualified_relations,
};
use super::FragmentContext;
use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity, relation_part_key};
use no_mistakes_postgres_sql::star_projection::{
    classify_qualified_wildcard, QualifiedWildcardTarget,
};
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[path = "row_wildcard/span.rs"]
mod span;

enum QualifiedTarget {
    Relation(Option<String>),
    ParenthesizedIdent { qualifier: String, ident: String },
    StaticCast(String),
    UnrecognizedExpr,
    SkipOuter,
}

pub(super) fn push_qualified(
    sql: &str,
    tokens: &[TokenWithSpan],
    (index, prev_prev_idx): (usize, Option<usize>),
    ctx: &FragmentContext,
    returning: bool,
    pos: (usize, usize),
    out: &mut Vec<FragmentStar>,
) {
    let target = resolve_qualifier(sql, tokens, prev_prev_idx, index);
    let func = enclosing_function(tokens, index);
    match target {
        QualifiedTarget::SkipOuter => {}
        QualifiedTarget::UnrecognizedExpr => {
            out.push(FragmentStar {
                returning,
                physical_target: false,
                qualifier: None,
                relation: None,
                within_function: func,
                line: pos.0,
                column: pos.1,
                kind: FragmentStarKind::UnrecognizedExpr,
            });
        }
        QualifiedTarget::StaticCast(type_name) => {
            out.push(FragmentStar {
                returning,
                physical_target: true,
                qualifier: None,
                relation: Some(type_name),
                within_function: func,
                line: pos.0,
                column: pos.1,
                kind: FragmentStarKind::StaticCast,
            });
        }
        QualifiedTarget::ParenthesizedIdent { qualifier, ident } => {
            push_resolved_name(ctx, Some(qualifier), func, returning, pos, Some(ident), out);
        }
        QualifiedTarget::Relation(qualifier) => {
            push_resolved_name(ctx, qualifier, func, returning, pos, None, out);
        }
    }
}

fn push_resolved_name(
    ctx: &FragmentContext,
    qualifier: Option<String>,
    func: Option<String>,
    returning: bool,
    pos: (usize, usize),
    paren_ident: Option<String>,
    out: &mut Vec<FragmentStar>,
) {
    let make_kind = |matched_local_non_base: bool| match &paren_ident {
        Some(ident) => FragmentStarKind::ParenthesizedIdent {
            ident: ident.clone(),
            scope_levels: FragmentScopeLevel {
                relations: token_scope_relations(ctx, returning),
                explicit_columns: ctx.explicit_columns.clone(),
                has_opaque: token_scope_is_opaque(ctx),
            }
            .into_levels(),
            matched_local_non_base,
            needs_ctx_fallback: false,
        },
        None => FragmentStarKind::Relation,
    };
    let resolved = qualifier.as_deref().map_or_else(Vec::new, |name| {
        resolve_qualified_relations(ctx, name, returning)
    });
    if !resolved.is_empty() {
        for (relation, physical, is_cte) in resolved {
            if !is_cte || paren_ident.is_some() {
                out.push(FragmentStar {
                    returning,
                    physical_target: physical && !is_cte,
                    qualifier: qualifier.clone(),
                    relation: (!is_cte).then_some(relation),
                    within_function: func.clone(),
                    line: pos.0,
                    column: pos.1,
                    kind: make_kind(is_cte),
                });
            }
        }
    } else if paren_ident.is_some()
        || !qualifier
            .as_deref()
            .is_some_and(|name| is_known_cte_or_derived(ctx, name))
    {
        let matched_local_non_base = paren_ident.is_some()
            && qualifier
                .as_deref()
                .is_some_and(|name| is_known_cte_or_derived(ctx, name));
        out.push(FragmentStar {
            returning,
            physical_target: false,
            qualifier,
            relation: None,
            within_function: func,
            line: pos.0,
            column: pos.1,
            kind: make_kind(matched_local_non_base),
        });
    }
}

fn token_scope_relations(ctx: &FragmentContext, returning: bool) -> Vec<String> {
    let mut relations = Vec::new();
    if returning {
        if let Some((target, _)) = &ctx.mutation_target {
            relations.push(target.clone());
        }
    }
    for pair @ (rel, _) in &ctx.from_relations {
        if !is_cte_relation(&ctx.ctes, rel)
            && !ctx.column_aliased_relations.iter().any(|c| c == pair)
            && !relations.iter().any(|r| r == rel)
        {
            relations.push(rel.clone());
        }
    }
    relations
}

fn token_scope_is_opaque(ctx: &FragmentContext) -> bool {
    !ctx.derived_aliases.is_empty()
        || ctx.has_derived_from
        || ctx
            .from_relations
            .iter()
            .any(|(rel, _)| is_cte_relation(&ctx.ctes, rel))
}

fn resolve_qualifier(
    sql: &str,
    tokens: &[TokenWithSpan],
    prev_prev_idx: Option<usize>,
    star_idx: usize,
) -> QualifiedTarget {
    let Some(idx) = prev_prev_idx else {
        return QualifiedTarget::Relation(None);
    };
    if !matches!(tokens[idx].token, Token::RParen) {
        return QualifiedTarget::Relation(read_qualified_name_backwards(tokens, idx, true));
    }
    classify_parenthesized(sql, tokens, idx, star_idx)
}

fn classify_parenthesized(
    sql: &str,
    tokens: &[TokenWithSpan],
    rparen_idx: usize,
    star_idx: usize,
) -> QualifiedTarget {
    match span::parse_parenthesized_kind(sql, tokens, rparen_idx, star_idx)
        .as_ref()
        .map(classify_qualified_wildcard)
    {
        Some(QualifiedWildcardTarget::ParenthesizedIdent(ident)) => {
            let ident_norm = ident_key(ident);
            QualifiedTarget::ParenthesizedIdent {
                qualifier: relation_part_key(&ident_norm),
                ident: ident_norm,
            }
        }
        Some(QualifiedWildcardTarget::StaticCast { type_name, .. }) => {
            QualifiedTarget::StaticCast(object_name_identity(type_name))
        }
        Some(QualifiedWildcardTarget::FixedRow(_)) => QualifiedTarget::SkipOuter,
        Some(QualifiedWildcardTarget::OtherExpr(_)) => QualifiedTarget::UnrecognizedExpr,
        _ => QualifiedTarget::Relation(None),
    }
}
