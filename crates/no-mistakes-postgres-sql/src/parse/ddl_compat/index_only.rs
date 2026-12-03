use super::{sequence_owner, word};
use sqlparser::ast::{CreateIndex, Spanned};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::{collections::BTreeMap, sync::Arc};

pub(crate) fn has_only(index: &CreateIndex, tokens: &[TokenWithSpan]) -> bool {
    let target = index.table_name.span().start;
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)));
    let mut previous_on = false;
    while let Some(token) = code.next() {
        if previous_on && word(token, "ONLY") {
            if code.next().is_some_and(|name| name.span.start == target) {
                return true;
            }
            previous_on = false;
        } else {
            previous_on = word(token, "ON");
        }
    }
    false
}

pub(in crate::parse) fn original_sources(
    tokens: &[TokenWithSpan],
) -> BTreeMap<Location, Arc<[TokenWithSpan]>> {
    tokens
        .split_inclusive(|token| token.token == Token::SemiColon)
        .filter_map(|chunk| {
            let mut code = chunk
                .iter()
                .filter(|token| !matches!(token.token, Token::Whitespace(_)));
            let head = code.next()?;
            let next = code.next()?;
            let create_index = word(head, "CREATE")
                && (word(next, "INDEX")
                    || (word(next, "UNIQUE")
                        && code.next().is_some_and(|token| word(token, "INDEX"))));
            let has_modifier = create_index
                && code.any(|token| word(token, "ON"))
                && code.next().is_some_and(|token| word(token, "ONLY"));
            let rewritten_objects = word(head, "COMMENT")
                || (word(head, "CREATE")
                    && chunk.iter().any(|token| {
                        word(token, "LIKE") || word(token, "TRIGGER") || word(token, "MATERIALIZED")
                    }));
            (has_modifier
                || rewritten_objects
                || (word(head, "ALTER")
                    && (word(next, "INDEX")
                        || (word(next, "TABLE") && super::inline_not_null::has_qualifier(chunk))))
                || (word(head, "ALTER")
                    && word(next, "SEQUENCE")
                    && sequence_owner(chunk).is_some()))
            .then(|| (head.span.start, Arc::from(chunk)))
        })
        .collect()
}
