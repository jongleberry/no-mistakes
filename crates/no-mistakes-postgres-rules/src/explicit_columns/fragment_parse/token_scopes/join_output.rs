use super::super::{is_kw, next_code, read_optional_alias, starts_with_query, update_paren_depth};
use super::{matching_close_paren, prev_code_index};
use super::{FragmentContext, OuterScope};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn alias_after(tokens: &[TokenWithSpan], close: usize) -> Option<String> {
    matches!(tokens.get(close)?.token, Token::RParen)
        .then(|| read_optional_alias(tokens, close + 1).1)
        .flatten()
}

pub(in crate::explicit_columns) fn visible(mut scope: OuterScope, hidden: &[String]) -> OuterScope {
    scope
        .relations
        .retain(|(_, binding)| binding.as_ref().is_none_or(|alias| !hidden.contains(alias)));
    scope.column_aliased_relations.retain(|aliased| {
        aliased
            .relation
            .1
            .as_ref()
            .is_none_or(|alias| !hidden.contains(alias))
    });
    scope
        .join_aliases
        .retain(|(alias, _)| !hidden.contains(alias));
    scope
        .derived_aliases
        .retain(|alias| !hidden.contains(alias));
    scope
}

pub(super) fn is_join_parenthesis(
    tokens: &[TokenWithSpan],
    open: usize,
    inner: &[TokenWithSpan],
) -> bool {
    let inner = unwrap_redundant_parentheses(inner);
    !starts_with_query(inner)
        && prev_code_index(tokens, open).is_some_and(|index| {
            [Keyword::FROM, Keyword::JOIN, Keyword::USING]
                .into_iter()
                .any(|keyword| is_kw(&tokens[index], keyword))
                || matches!(tokens[index].token, Token::Comma | Token::LParen)
                    && has_top_level_join(inner)
        })
}

pub(in super::super) fn is_derived_query(inner: &[TokenWithSpan]) -> bool {
    starts_with_query(unwrap_redundant_parentheses(inner))
}

fn unwrap_redundant_parentheses(mut tokens: &[TokenWithSpan]) -> &[TokenWithSpan] {
    while let Some((open, token)) = next_code(tokens, 0) {
        if !matches!(token.token, Token::LParen) {
            break;
        }
        let close = matching_close_paren(tokens, open);
        if close == tokens.len() || next_code(tokens, close + 1).is_some() {
            break;
        }
        tokens = &tokens[open + 1..close];
    }
    tokens
}

fn has_top_level_join(tokens: &[TokenWithSpan]) -> bool {
    let mut depth = 0;
    tokens.iter().any(|token| {
        !update_paren_depth(token, &mut depth) && depth == 0 && is_kw(token, Keyword::JOIN)
    })
}

impl From<FragmentContext> for OuterScope {
    fn from(context: FragmentContext) -> Self {
        Self {
            ctes: context.ctes,
            relations: context.from_relations,
            column_aliased_relations: context.column_aliased_relations,
            join_aliases: context.join_aliases,
            mutation_target: context.mutation_target,
            opaque_columns: context.has_derived_from,
            derived_aliases: context.derived_aliases,
        }
    }
}
