use crate::parse::PreparedSql;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::sync::Arc;

/// A complete embedded statement and its location before executor source mapping.
#[derive(Clone, PartialEq, Eq)]
pub struct SqlPlanQuery {
    pub query: crate::SqlComplexQuery,
    pub column: usize,
    pub key: PlanStatementKey,
    /// Token positions were rewritten or missing, so a block marker cannot be proved.
    pub marker_unproven: bool,
}

/// Preserve clauses stored outside the policy AST, including conflict predicates.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PlanStatementKey(Arc<[Token]>);

impl PlanStatementKey {
    pub fn scenario(sql: &str) -> Option<Self> {
        let prepared = PreparedSql::new(sql);
        let mut locations = Vec::new();
        let statements = prepared
            .parse_policy_with_locations(Some(&mut locations))
            .ok()?;
        let [start] = locations.as_slice() else {
            return None;
        };
        (statements.len() == 1).then(|| Self::statement(prepared.plan_statement(*start)))
    }

    pub(crate) fn statement(tokens: &[TokenWithSpan]) -> Self {
        let key = tokens
            .iter()
            .filter_map(|token| match &token.token {
                Token::Whitespace(_) | Token::EOF => None,
                Token::Word(word) if word.keyword != Keyword::NoKeyword => {
                    let mut word = word.clone();
                    word.value.make_ascii_uppercase();
                    Some(Token::Word(word))
                }
                token => Some(token.clone()),
            })
            .collect();
        Self(key)
    }
}
