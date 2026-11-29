use super::super::read_optional_alias;
use super::{FragmentContext, OuterScope};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn alias_after(tokens: &[TokenWithSpan], close: usize) -> Option<String> {
    matches!(tokens.get(close)?.token, Token::RParen)
        .then(|| read_optional_alias(tokens, close + 1).1)
        .flatten()
}

pub(super) fn visible(mut scope: OuterScope, hidden: Option<&str>) -> OuterScope {
    if let Some(hidden) = hidden {
        scope
            .relations
            .retain(|(_, binding)| binding.as_deref() != Some(hidden));
        scope.join_aliases.retain(|(alias, _)| alias != hidden);
        scope.derived_aliases.retain(|alias| alias != hidden);
    }
    scope
}

impl From<FragmentContext> for OuterScope {
    fn from(context: FragmentContext) -> Self {
        Self {
            ctes: context.ctes,
            relations: context.from_relations,
            join_aliases: context.join_aliases,
            mutation_target: context.mutation_target,
            derived_aliases: context.derived_aliases,
        }
    }
}

pub(super) fn inherit_ctes(scopes: &mut [OuterScope]) {
    let mut ctes = Vec::new();
    for scope in scopes.iter_mut().rev() {
        scope.ctes.append(&mut ctes);
        ctes.clone_from(&scope.ctes);
    }
}
