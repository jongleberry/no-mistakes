use super::super::fragment_ast::FragmentStar;
use super::readers::read_qualified_name_backwards;
use super::token_scopes::{
    enclosing_function, is_known_cte_or_derived, resolve_qualified_relations,
};
use super::FragmentContext;
use no_mistakes_postgres_sql::idents::{ident_key, relation_part_key};
use no_mistakes_postgres_sql::parse::parse_postgres_sql;
use no_mistakes_postgres_sql::star_projection::{
    classify_qualified_wildcard, QualifiedWildcardTarget,
};
use sqlparser::ast::{SelectItem, SetExpr, Statement};
use sqlparser::tokenizer::{Token, TokenWithSpan};

enum QualifiedTarget {
    Resolved(Option<String>),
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
    let qualifier = match resolve_qualifier(sql, tokens, prev_prev_idx, index) {
        QualifiedTarget::Resolved(qualifier) => qualifier,
        QualifiedTarget::SkipOuter => return,
    };
    let func = enclosing_function(tokens, index);
    let resolved = qualifier.as_deref().map_or_else(Vec::new, |name| {
        resolve_qualified_relations(ctx, name, returning)
    });
    if !resolved.is_empty() {
        for (relation, physical, is_cte) in resolved {
            if !is_cte {
                out.push(FragmentStar {
                    returning,
                    physical_target: physical,
                    qualifier: qualifier.clone(),
                    relation: Some(relation),
                    within_function: func.clone(),
                    line: pos.0,
                    column: pos.1,
                });
            }
        }
    } else if !qualifier
        .as_deref()
        .is_some_and(|name| is_known_cte_or_derived(ctx, name))
    {
        out.push(FragmentStar {
            returning,
            physical_target: false,
            qualifier,
            relation: None,
            within_function: func,
            line: pos.0,
            column: pos.1,
        });
    }
}

fn resolve_qualifier(
    sql: &str,
    tokens: &[TokenWithSpan],
    prev_prev_idx: Option<usize>,
    star_idx: usize,
) -> QualifiedTarget {
    let Some(idx) = prev_prev_idx else {
        return QualifiedTarget::Resolved(None);
    };
    if !matches!(tokens[idx].token, Token::RParen) {
        return QualifiedTarget::Resolved(read_qualified_name_backwards(tokens, idx, true));
    }
    classify_parenthesized(sql, tokens, idx, star_idx)
}

fn classify_parenthesized(
    sql: &str,
    tokens: &[TokenWithSpan],
    rparen_idx: usize,
    star_idx: usize,
) -> QualifiedTarget {
    match parse_parenthesized_kind(sql, tokens, rparen_idx, star_idx)
        .as_ref()
        .map(classify_qualified_wildcard)
    {
        Some(QualifiedWildcardTarget::ParenthesizedIdent(ident)) => {
            QualifiedTarget::Resolved(Some(relation_part_key(&ident_key(ident))))
        }
        Some(QualifiedWildcardTarget::FixedRow(_) | QualifiedWildcardTarget::OtherExpr(_)) => {
            QualifiedTarget::SkipOuter
        }
        _ => QualifiedTarget::Resolved(None),
    }
}

fn parse_parenthesized_kind(
    sql: &str,
    tokens: &[TokenWithSpan],
    rparen_idx: usize,
    star_idx: usize,
) -> Option<sqlparser::ast::SelectItemQualifiedWildcardKind> {
    let open_idx = matching_lparen(tokens, rparen_idx)?;
    let start = byte_offset(
        sql,
        tokens[open_idx].span.start.line,
        tokens[open_idx].span.start.column,
    )?;
    let end = byte_offset(
        sql,
        tokens[star_idx].span.end.line,
        tokens[star_idx].span.end.column,
    )?;
    let expr_star = sql.get(start..end)?;
    let statements = parse_postgres_sql(&format!("SELECT {expr_star}")).ok()?;
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [SelectItem::QualifiedWildcard(kind, _)] = select.projection.as_slice() else {
        return None;
    };
    Some(kind.clone())
}

fn matching_lparen(tokens: &[TokenWithSpan], rparen_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for idx in (0..=rparen_idx).rev() {
        match tokens[idx].token {
            Token::RParen => depth += 1,
            Token::LParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn byte_offset(sql: &str, line: u64, column: u64) -> Option<usize> {
    let target_line = usize::try_from(line).ok()?.checked_sub(1)?;
    let target_col = usize::try_from(column).ok()?.checked_sub(1)?;
    let line_start: usize = sql
        .split_inclusive('\n')
        .take(target_line)
        .map(str::len)
        .sum();
    let rest = sql.get(line_start..)?;
    rest.char_indices()
        .nth(target_col)
        .map(|(col_offset, _)| line_start + col_offset)
        .or_else(|| (rest.chars().count() == target_col).then_some(sql.len()))
}
