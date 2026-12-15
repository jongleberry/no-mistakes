use no_mistakes_postgres_sql::parse::parse_postgres_sql;
use sqlparser::ast::{SelectItem, SetExpr, Statement};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn parse_parenthesized_kind(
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
