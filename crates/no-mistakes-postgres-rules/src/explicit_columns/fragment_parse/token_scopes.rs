use super::readers::{prev_code_index, read_qualified_name_backwards};
use super::{context::extract_context_from_tokens, parenthesized_join};
use super::{is_kw, FragmentContext, OuterScope};
pub(super) mod join_output;
mod resolution;
pub(super) use resolution::{
    is_cte_relation, is_known_cte_or_derived, resolve_qualified_relations,
};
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
        let mut inner = FragmentContext::default();
        extract_context_from_tokens(slice, &mut inner);
        if !inner.from_relations.is_empty()
            || inner.mutation_target.is_some()
            || super::starts_with_query(slice)
        {
            inner.ctes = super::cte_scope::visible_ctes_at_token(tokens, star_index);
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
    let mut boundary = tokens[cursor].span.start;
    let mut hidden_outputs = Vec::new();
    while let Some(open) = enclosing_open_paren(tokens, cursor) {
        let close = matching_close_paren(tokens, open);
        let slice = &tokens[open + 1..close];
        let join = join_output::is_join_parenthesis(tokens, open, slice);
        let mut parent = local_context(slice, join);
        if let Some(prefix) = visible_prefix(slice, &parent, boundary) {
            parent = local_context(prefix, join);
        }
        let mut scope: OuterScope = parent.into();
        scope.ctes = super::cte_scope::visible_ctes_at_token(tokens, cursor);
        inner
            .outer_scopes
            .push(join_output::visible(scope, &hidden_outputs));
        if join {
            hidden_outputs.extend(join_output::alias_after(tokens, close));
        } else {
            // Joins share their query level. Keep the derived input's opening
            // parenthesis across them, including any redundant query wrapper.
            boundary = tokens[open].span.start;
            if super::starts_with_query(slice) {
                hidden_outputs.clear();
            }
        }
        cursor = open;
    }
    let root = visible_prefix(tokens, outer, boundary);
    let mut scope: OuterScope = match root {
        Some(prefix) => local_context(prefix, false).into(),
        None => OuterScope {
            ctes: Vec::new(),
            relations: outer.from_relations.clone(),
            column_aliased_relations: outer.column_aliased_relations.clone(),
            join_aliases: outer.join_aliases.clone(),
            mutation_target: outer.mutation_target.clone(),
            opaque_columns: outer.has_derived_from,
            derived_aliases: outer.derived_aliases.clone(),
        },
    };
    scope.ctes = super::cte_scope::visible_ctes_at_token(tokens, cursor);
    inner
        .outer_scopes
        .push(join_output::visible(scope, &hidden_outputs));
}

fn local_context(tokens: &[TokenWithSpan], join: bool) -> FragmentContext {
    if join {
        return parenthesized_join::parse(tokens);
    }
    let mut context = FragmentContext::default();
    extract_context_from_tokens(tokens, &mut context);
    context
}

fn visible_prefix<'a>(
    tokens: &'a [TokenWithSpan],
    context: &FragmentContext,
    boundary: Location,
) -> Option<&'a [TokenWithSpan]> {
    let open = tokens.partition_point(|t| t.span.start < boundary);
    if let Some(i) = prev_code_index(tokens, open).filter(|&i| is_kw(&tokens[i], Keyword::LATERAL))
    {
        return Some(&tokens[..i]);
    }
    // Non-lateral FROM queries skip only this level, keeping farther correlations.
    if context.derived_queries.contains(&boundary) {
        return Some(&[]);
    }
    let (start, _) = context
        .function_arguments
        .iter()
        .find(|(_, args)| args.start <= boundary && boundary < args.end)?;
    let end = tokens.partition_point(|token| token.span.start < *start);
    Some(&tokens[..end])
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

pub(in super::super) fn in_closed_query(tokens: &[TokenWithSpan], index: usize) -> bool {
    enclosing_open_paren(tokens, index).is_some_and(|open| {
        super::starts_with_query(&tokens[open + 1..index])
            && matching_close_paren(tokens, open) < tokens.len()
    })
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
