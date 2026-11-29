use super::context::{extract_context_from_tokens, parse_parenthesized_join};
use super::readers::{prev_code_index, read_qualified_name_backwards};
use super::{is_kw, FragmentContext, OuterScope};
mod join_output;
mod resolution;
use no_mistakes_postgres_sql::idents::relation_suffix_key;
pub(super) use resolution::{is_known_cte_or_derived, resolve_qualified_relations};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

pub(super) fn scope_context(
    tokens: &[TokenWithSpan],
    star_index: usize,
    outer: &FragmentContext,
) -> Option<FragmentContext> {
    let mut cursor = star_index;
    while let Some(open) = enclosing_open_paren(tokens, cursor) {
        let close = matching_close_paren(tokens, open);
        let slice = &tokens[open + 1..close];
        let mut inner = FragmentContext {
            ctes: outer.ctes.clone(),
            ..Default::default()
        };
        extract_context_from_tokens(slice, &mut inner);
        if !inner.from_relations.is_empty()
            || inner.mutation_target.is_some()
            || super::starts_with_query(slice)
        {
            collect_ancestors(tokens, open, outer, &mut inner);
            return Some(inner);
        }
        cursor = open;
    }
    None
}

fn collect_ancestors(
    tokens: &[TokenWithSpan],
    mut cursor: usize,
    outer: &FragmentContext,
    inner: &mut FragmentContext,
) {
    let mut hidden_output = None;
    while let Some(open) = enclosing_open_paren(tokens, cursor) {
        let close = matching_close_paren(tokens, open);
        let mut parent_ctes = FragmentContext::default();
        extract_context_from_tokens(&tokens[open + 1..cursor], &mut parent_ctes);
        inner.ctes.extend(parent_ctes.ctes);
        let slice = &tokens[open + 1..close];
        let join = is_join_parenthesis(tokens, open, slice) && !super::starts_with_query(slice);
        let mut parent = local_context(slice, join);
        if let Some(prefix) = function_scope_prefix(slice, &parent, tokens[cursor].span.start) {
            parent = local_context(prefix, join);
        }
        inner.outer_scopes.push(join_output::visible(
            parent.into(),
            hidden_output.as_deref(),
        ));
        hidden_output = if join {
            join_output::alias_after(tokens, close)
        } else {
            None
        };
        cursor = open;
    }
    let root = function_scope_prefix(tokens, outer, tokens[cursor].span.start);
    let scope = match root {
        Some(prefix) => local_context(prefix, false).into(),
        None => OuterScope {
            relations: outer.from_relations.clone(),
            join_aliases: outer.join_aliases.clone(),
            mutation_target: outer.mutation_target.clone(),
            derived_aliases: outer.derived_aliases.clone(),
        },
    };
    inner
        .outer_scopes
        .push(join_output::visible(scope, hidden_output.as_deref()));
}

fn local_context(tokens: &[TokenWithSpan], join: bool) -> FragmentContext {
    if join {
        return parse_parenthesized_join(tokens);
    }
    let mut context = FragmentContext::default();
    extract_context_from_tokens(tokens, &mut context);
    context
}

fn function_scope_prefix<'a>(
    tokens: &'a [TokenWithSpan],
    context: &FragmentContext,
    child: Location,
) -> Option<&'a [TokenWithSpan]> {
    let (start, _) = context
        .function_arguments
        .iter()
        .find(|(_, args)| args.start <= child && child < args.end)?;
    let end = tokens.partition_point(|token| token.span.start < *start);
    Some(&tokens[..end])
}

fn is_join_parenthesis(tokens: &[TokenWithSpan], open: usize, inner: &[TokenWithSpan]) -> bool {
    prev_code_index(tokens, open).is_some_and(|index| {
        [Keyword::FROM, Keyword::JOIN, Keyword::USING]
            .into_iter()
            .any(|keyword| is_kw(&tokens[index], keyword))
            || matches!(tokens[index].token, Token::Comma | Token::LParen)
                && has_top_level_join(inner)
    })
}

fn has_top_level_join(tokens: &[TokenWithSpan]) -> bool {
    let mut depth = 0;
    tokens.iter().any(|token| {
        !super::update_paren_depth(token, &mut depth) && depth == 0 && is_kw(token, Keyword::JOIN)
    })
}

pub(super) fn is_distinct_on_rparen(tokens: &[TokenWithSpan], rparen_index: usize) -> bool {
    let Some(open) = enclosing_open_paren(tokens, rparen_index) else {
        return false;
    };
    let Some(on_idx) = prev_code_index(tokens, open) else {
        return false;
    };
    if !is_kw(&tokens[on_idx], Keyword::ON) {
        return false;
    }
    prev_code_index(tokens, on_idx).is_some_and(|idx| is_kw(&tokens[idx], Keyword::DISTINCT))
}

fn enclosing_open_paren(tokens: &[TokenWithSpan], star_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for idx in (0..star_index).rev() {
        match tokens[idx].token {
            Token::RParen => depth += 1,
            Token::LParen if depth == 0 => return Some(idx),
            Token::LParen => depth -= 1,
            _ => {}
        }
    }
    None
}

fn matching_close_paren(tokens: &[TokenWithSpan], open: usize) -> usize {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open + 1) {
        match tok.token {
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => return idx,
            Token::RParen => depth -= 1,
            _ => {}
        }
    }
    tokens.len()
}

pub(super) fn enclosing_function(tokens: &[TokenWithSpan], star_index: usize) -> Option<String> {
    let mut cursor = star_index;
    while let Some(open) = enclosing_open_paren(tokens, cursor) {
        if super::starts_with_query(&tokens[open + 1..star_index]) {
            return None;
        }
        let prev = (0..open)
            .rev()
            .find(|&j| !matches!(tokens[j].token, Token::Whitespace(_)))?;
        match &tokens[prev].token {
            Token::LParen => cursor = open,
            Token::Word(word)
                if !matches!(
                    word.keyword,
                    sqlparser::keywords::Keyword::SELECT
                        | sqlparser::keywords::Keyword::WHERE
                        | sqlparser::keywords::Keyword::AND
                        | sqlparser::keywords::Keyword::OR
                        | sqlparser::keywords::Keyword::IN
                        | sqlparser::keywords::Keyword::EXISTS
                        | sqlparser::keywords::Keyword::ON
                        | sqlparser::keywords::Keyword::THEN
                        | sqlparser::keywords::Keyword::ELSE
                        | sqlparser::keywords::Keyword::WHEN
                        | sqlparser::keywords::Keyword::CASE
                        | sqlparser::keywords::Keyword::NOT
                        | sqlparser::keywords::Keyword::RETURNING
                ) =>
            {
                return read_qualified_name_backwards(tokens, prev, false);
            }
            _ => return None,
        }
    }
    None
}

pub(super) fn is_cte_relation(ctx: &FragmentContext, rel: &str) -> bool {
    relation_suffix_key(rel) == rel && ctx.ctes.iter().any(|name| name == rel)
}
