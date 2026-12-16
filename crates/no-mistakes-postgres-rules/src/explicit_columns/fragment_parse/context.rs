use super::{
    is_kw, next_code, read_optional_alias, read_table_and_alias, skip_paren_group, FragmentContext,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[derive(Default)]
struct ClauseState {
    in_from: bool,
    in_join: bool,
    delete: bool,
}

pub(super) fn extract_context_from_tokens(tokens: &[TokenWithSpan], ctx: &mut FragmentContext) {
    let mut index = 0;
    let mut depth = 0usize;
    let mut state = ClauseState::default();
    while let Some((i, token)) = next_code(tokens, index) {
        index = i + 1;
        if super::update_paren_depth(token, &mut depth) || depth > 0 {
            continue;
        }
        index = step_top_level(tokens, i, token, index, &mut state, ctx);
    }
    ctx.ctes.extend(super::cte_scope::visible_ctes_at_token(
        tokens,
        tokens.len(),
    ));
}

fn step_top_level(
    tokens: &[TokenWithSpan],
    i: usize,
    token: &TokenWithSpan,
    index: usize,
    state: &mut ClauseState,
    ctx: &mut FragmentContext,
) -> usize {
    if is_kw(token, Keyword::WITH) {
        state.in_from = false;
        state.in_join = false;
        return index;
    }
    if state.in_from && matches!(token.token, Token::Comma) {
        state.in_join = false;
        if let Some(next_i) = consume_from_factor(tokens, index, false, false, ctx) {
            return next_i;
        }
    }
    consume_clause_relation(tokens, i, token, index, state, ctx)
}

fn consume_from_factor(
    tokens: &[TokenWithSpan],
    mut index: usize,
    is_into: bool,
    delete_from: bool,
    ctx: &mut FragmentContext,
) -> Option<usize> {
    if !is_into {
        if let Some((lat_i, lat_tok)) = next_code(tokens, index) {
            if is_kw(lat_tok, Keyword::LATERAL) {
                index = lat_i + 1;
            }
        }
        if let Some((paren_i, tok)) = next_code(tokens, index) {
            if matches!(tok.token, Token::LParen) {
                let after = skip_paren_group(tokens, paren_i);
                let (end, alias) = read_optional_alias(tokens, after);
                let (end, has_col_aliases) = super::readers::consume_column_alias_list(
                    tokens,
                    end,
                    &mut ctx.explicit_columns,
                );
                ctx.has_derived_from |= has_col_aliases;
                let inner_end = if after > paren_i + 1
                    && matches!(tokens.get(after - 1).map(|t| &t.token), Some(Token::RParen))
                {
                    after - 1
                } else {
                    after
                };
                let inner = &tokens[paren_i + 1..inner_end];
                if super::token_scopes::join_output::is_derived_query(inner) {
                    ctx.derived_queries.push(tok.span.start);
                    ctx.has_derived_from = true;
                    if let Some(name) = alias {
                        ctx.derived_aliases.push(name);
                    }
                } else {
                    extract_parenthesized_join(inner, alias.as_deref(), ctx);
                }
                return Some(end);
            }
        }
        if let Some(end) = super::clauses::consume_table_function(tokens, index, ctx) {
            return Some(end);
        }
    }
    let (next_i, rel) = read_table_and_alias(tokens, index)?;
    let (next_i, has_col_aliases) =
        super::readers::consume_column_alias_list(tokens, next_i, &mut ctx.explicit_columns);
    if has_col_aliases {
        ctx.has_derived_from = true;
        if !is_into {
            ctx.column_aliased_relations.push(rel.clone());
        }
    }
    if is_into {
        ctx.mutation_target = Some(rel);
    } else {
        if delete_from && ctx.mutation_target.is_none() {
            ctx.mutation_target = Some(rel.clone());
        }
        ctx.from_relations.push(rel);
    }
    Some(next_i)
}

fn extract_parenthesized_join(
    inner: &[TokenWithSpan],
    outer_alias: Option<&str>,
    ctx: &mut FragmentContext,
) {
    let mut sub = parse_parenthesized_join(inner);
    if let Some(alias) = outer_alias {
        sub.join_aliases.clear();
        let derived_alias = sub.from_relations.is_empty().then(|| alias.to_owned());
        sub.derived_aliases = derived_alias.into_iter().collect();
        for (table, binding) in &mut sub.from_relations {
            ctx.join_aliases.push((alias.to_string(), table.clone()));
            *binding = Some(alias.to_string());
        }
    }
    ctx.from_relations.extend(sub.from_relations);
    ctx.join_aliases.extend(sub.join_aliases);
    ctx.derived_aliases.extend(sub.derived_aliases);
    ctx.column_aliased_relations
        .extend(sub.column_aliased_relations);
    ctx.explicit_columns.extend(sub.explicit_columns);
    ctx.has_derived_from |= sub.has_derived_from;
    ctx.derived_queries.extend(sub.derived_queries);
    ctx.function_arguments.extend(sub.function_arguments);
}

pub(super) fn parse_parenthesized_join(inner: &[TokenWithSpan]) -> FragmentContext {
    let mut sub = FragmentContext::default();
    if let Some(next_i) = consume_from_factor(inner, 0, false, false, &mut sub) {
        extract_context_from_tokens(&inner[next_i..], &mut sub);
    }
    sub
}

fn consume_clause_relation(
    tokens: &[TokenWithSpan],
    i: usize,
    token: &TokenWithSpan,
    index: usize,
    state: &mut ClauseState,
    ctx: &mut FragmentContext,
) -> usize {
    if is_kw(token, Keyword::UPDATE) {
        state.in_from = false;
        state.in_join = false;
        let is_do = (0..i)
            .rev()
            .find(|&j| !matches!(tokens[j].token, Token::Whitespace(_)))
            .is_some_and(|j| is_kw(&tokens[j], Keyword::DO));
        if !is_do {
            if let Some((next_i, rel)) = read_table_and_alias(tokens, index) {
                ctx.mutation_target = Some(rel);
                return next_i;
            }
        }
    } else if is_kw(token, Keyword::INTO)
        || is_kw(token, Keyword::FROM)
        || (is_kw(token, Keyword::USING) && !state.in_join && state.delete)
    {
        let is_into = is_kw(token, Keyword::INTO);
        state.in_from = !is_into;
        state.in_join = false;
        let delete_from = state.delete && is_kw(token, Keyword::FROM);
        if let Some(next_i) = consume_from_factor(tokens, index, is_into, delete_from, ctx) {
            return next_i;
        }
    } else if is_kw(token, Keyword::JOIN) {
        state.in_from = true;
        state.in_join = true;
        if let Some(next_i) = consume_from_factor(tokens, index, false, false, ctx) {
            return next_i;
        }
    } else if super::clauses::ends_from_list(token) {
        if is_kw(token, Keyword::SELECT) || is_kw(token, Keyword::DELETE) {
            state.delete = is_kw(token, Keyword::DELETE);
        }
        state.in_from = false;
        state.in_join = false;
    }
    index
}
