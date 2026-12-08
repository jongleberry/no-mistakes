use sqlparser::ast::{ColumnDef, Expr, Ident, IndexColumn, Spanned};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

pub(super) fn check_constraint_line(
    tokens: &[TokenWithSpan],
    expr: &Expr,
    name: Option<&Ident>,
    fallback: usize,
) -> usize {
    let anchor = expr.span().start;
    backward_keyword_line(tokens, anchor, Keyword::CHECK, true)
        .unwrap_or_else(|| fallback_line(name, anchor.line, fallback))
}

pub(super) fn key_constraint_line(
    tokens: &[TokenWithSpan],
    columns: &[IndexColumn],
    name: Option<&Ident>,
    keyword: Keyword,
    fallback: usize,
) -> usize {
    let anchor = columns
        .first()
        .map(|col| col.span().start)
        .unwrap_or(Location { line: 0, column: 0 });
    backward_keyword_line(tokens, anchor, keyword, true)
        .unwrap_or_else(|| fallback_line(name, anchor.line, fallback))
}

pub(super) fn inline_option_keyword_line(
    tokens: &[TokenWithSpan],
    column: &ColumnDef,
    opt_name: Option<&Ident>,
    keyword: Keyword,
    fallback: usize,
) -> usize {
    let after = opt_name
        .map(|ident| ident.span.end)
        .unwrap_or(column.name.span.end);
    forward_keyword_in_clause(tokens, after, keyword)
        .unwrap_or_else(|| fallback_line(opt_name, 0, fallback))
}

pub(super) fn fk_constraint_line(
    tokens: &[TokenWithSpan],
    fk: &sqlparser::ast::ForeignKeyConstraint,
    inline: bool,
    fallback: usize,
) -> usize {
    let anchor = fk
        .columns
        .first()
        .map(|ident| ident.span.start)
        .filter(|loc| loc.line > 0)
        .unwrap_or_else(|| fk.foreign_table.span().start);
    let keyword = if inline {
        Keyword::REFERENCES
    } else {
        Keyword::FOREIGN
    };
    backward_keyword_line(tokens, anchor, keyword, !inline)
        .unwrap_or_else(|| nonzero_line(fk.span().start.line, fallback))
}

fn fallback_line(name: Option<&Ident>, anchor_line: u64, fallback: usize) -> usize {
    nonzero_line(
        name.map_or(0, |ident| ident.span.start.line),
        nonzero_line(anchor_line, fallback),
    )
}

fn backward_keyword_line(
    tokens: &[TokenWithSpan],
    anchor: Location,
    keyword: Keyword,
    require_lparen: bool,
) -> Option<usize> {
    if tokens.is_empty() || anchor.line == 0 {
        return None;
    }
    let idx = tokens.partition_point(|token| token.span.start < anchor);
    let mut exited_lparen = !require_lparen;
    for token in tokens[..idx].iter().rev() {
        match &token.token {
            Token::Whitespace(_) => continue,
            Token::LParen => exited_lparen = true,
            Token::Word(word)
                if exited_lparen && word.quote_style.is_none() && word.keyword == keyword =>
            {
                return usize::try_from(token.span.start.line)
                    .ok()
                    .filter(|line| *line > 0);
            }
            _ => {}
        }
    }
    None
}

fn forward_keyword_in_clause(
    tokens: &[TokenWithSpan],
    after: Location,
    keyword: Keyword,
) -> Option<usize> {
    if tokens.is_empty() || after.line == 0 {
        return None;
    }
    let start = tokens.partition_point(|token| token.span.start < after);
    let mut depth = 0usize;
    for token in &tokens[start..] {
        match &token.token {
            Token::Whitespace(_) => continue,
            Token::LParen => depth += 1,
            Token::RParen if depth > 0 => depth -= 1,
            Token::Word(word)
                if depth == 0 && word.quote_style.is_none() && word.keyword == keyword =>
            {
                return usize::try_from(token.span.start.line)
                    .ok()
                    .filter(|line| *line > 0);
            }
            _ => {}
        }
    }
    None
}

pub(super) fn nonzero_line(line: u64, fallback: usize) -> usize {
    usize::try_from(line)
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(fallback)
}

pub(in crate::schema_state::extract) fn identity_kind(
    generated_as: Option<sqlparser::ast::GeneratedAs>,
) -> crate::schema_state::model::SchemaIdentityKind {
    match generated_as {
        Some(sqlparser::ast::GeneratedAs::Always) => {
            crate::schema_state::model::SchemaIdentityKind::Always
        }
        _ => crate::schema_state::model::SchemaIdentityKind::ByDefault,
    }
}

pub(in crate::schema_state::extract) fn is_deferrable(
    characteristics: Option<&sqlparser::ast::ConstraintCharacteristics>,
) -> bool {
    characteristics.is_some_and(|options| {
        options
            .deferrable
            .unwrap_or(options.initially == Some(sqlparser::ast::DeferrableInitial::Deferred))
    })
}
