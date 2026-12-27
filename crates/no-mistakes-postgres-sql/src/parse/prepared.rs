mod retry;
use super::{normalize_copy_data, normalize_table_queries, PostgresParseError};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, Ref, RefCell};

/// One request's aligned SQL text and located tokens. Parser rewrites use a clone;
/// row-bound identity and sweeps borrow the original located stream.
pub struct PreparedSql<'a> {
    normalized: Cow<'a, str>,
    source_positions_preserved: Cell<bool>,
    recovered_tokens: OnceCell<Vec<TokenWithSpan>>,
    tokens: OnceCell<Result<Vec<TokenWithSpan>, PostgresParseError>>,
    functions: RefCell<Vec<super::super::SqlFunctionCallFact>>,
    policy_arbiters: RefCell<Vec<super::super::source::PolicyArbiter>>,
}

impl<'a> PreparedSql<'a> {
    pub fn new(sql: &'a str) -> Self {
        Self {
            normalized: normalize_copy_data(sql),
            tokens: OnceCell::new(),
            recovered_tokens: OnceCell::new(),
            functions: RefCell::new(Vec::new()),
            policy_arbiters: RefCell::new(Vec::new()),
            source_positions_preserved: Cell::new(true),
        }
    }

    /// Map rewritten token spans back before building any AST or source facts.
    pub fn with_mapped_tokens(
        source: &'a str,
        rewritten: &str,
        restore: impl FnMut(&mut TokenWithSpan),
    ) -> Option<Self> {
        let retry = PreparedSql::new(rewritten);
        let mut tokens = retry.located().ok()?.clone();
        tokens.iter_mut().for_each(restore);
        let mut original = Self::new(source);
        original.tokens = OnceCell::from(Ok(tokens));
        Some(original)
    }

    pub(crate) fn plan_statement(&self, start: Location) -> &[TokenWithSpan] {
        let tokens = self
            .recovered_tokens
            .get()
            .map_or_else(|| self.tokens(), Vec::as_slice);
        let first = tokens.partition_point(|token| token.span.start < start);
        super::lenient::located_chunks(&tokens[first..])
            .next()
            .unwrap_or_default()
    }

    pub fn normalized(&self) -> &str {
        &self.normalized
    }

    pub fn tokens(&self) -> &[TokenWithSpan] {
        self.located().map_or(&[], Vec::as_slice)
    }

    pub fn keyword_is_absent(&self, keyword: Keyword) -> bool {
        self.located().is_ok_and(|tokens| {
            !tokens.iter().any(|token| {
                matches!(&token.token, Token::Word(word)
                    if word.quote_style.is_none() && word.keyword == keyword)
            })
        })
    }

    pub fn statement_head_is_absent(&self, keywords: &[Keyword]) -> bool {
        self.located().is_ok_and(|tokens| {
            !super::lenient::located_chunks(tokens).any(|chunk| {
                matches!(chunk.iter().find(|token| !matches!(token.token, Token::Whitespace(_))),
                    Some(token) if matches!(&token.token, Token::Word(word)
                        if word.quote_style.is_none() && keywords.contains(&word.keyword)))
            })
        })
    }

    pub(crate) fn tokens_preserve_source_positions(&self) -> bool {
        let _ = self.located();
        self.source_positions_preserved.get()
    }

    pub(crate) fn parse(&self) -> Result<Vec<Statement>, PostgresParseError> {
        self.parse_with_policy(false, None)
    }

    /// Prepared checks retain auxiliary conflict syntax as facts, never public ASTs.
    pub fn parse_policy(&self) -> Result<Vec<Statement>, PostgresParseError> {
        self.parse_policy_with_locations(None)
    }

    pub fn parse_policy_with_locations(
        &self,
        locations: Option<&mut Vec<Location>>,
    ) -> Result<Vec<Statement>, PostgresParseError> {
        self.parse_with_policy(true, locations)
    }

    fn parse_with_policy(
        &self,
        policy: bool,
        locations: Option<&mut Vec<Location>>,
    ) -> Result<Vec<Statement>, PostgresParseError> {
        self.functions.borrow_mut().clear();
        self.policy_arbiters.borrow_mut().clear();
        let located = self.located().map_err(Clone::clone)?;
        let mut tokens = super::radix_numbers::repair(located).unwrap_or_else(|| located.clone());
        normalize_table_queries(&mut tokens);
        super::ddl_compat::normalize(&mut tokens);
        let recursive_views = super::recursive_view::prepare(&mut tokens);
        let fetch = super::fetch_expression::prepare(&mut tokens);
        let row_wildcards = super::row_wildcard::prepare(&mut tokens);
        super::named_arguments::accept_infix(&mut tokens);
        let (mut statements, functions, arbiters) = if policy {
            super::super::source::parse_conflict_program(tokens, locations)
        } else {
            super::super::source::conceal_body_keyword(&mut tokens);
            Parser::new(super::super::source::dialect_for(&tokens))
                .with_tokens_with_locations(tokens)
                .parse_statements()
                .map(|statements| (statements, Vec::new(), Vec::new()))
        }
        .map_err(PostgresParseError::from)?;
        if statements
            .iter()
            .any(|statement| matches!(statement, Statement::Vacuum(_)))
            && !super::lenient::vacuum_chunks_are_valid(located)
        {
            return Err(PostgresParseError {
                message: "invalid PostgreSQL VACUUM statement".to_owned(),
            });
        }
        super::fetch_expression::restore(&mut statements, &fetch);
        row_wildcards.restore_all(&mut statements)?;
        for statement in &mut statements {
            recursive_views.validate(statement)?;
            recursive_views.restore(statement);
        }
        super::named_arguments::rewrite(&mut statements);
        *self.functions.borrow_mut() = functions;
        *self.policy_arbiters.borrow_mut() = arbiters;
        Ok(statements)
    }

    pub fn functions(&self) -> Ref<'_, Vec<super::super::SqlFunctionCallFact>> {
        self.functions.borrow()
    }

    pub(crate) fn policy_arbiters(&self) -> Ref<'_, Vec<super::super::source::PolicyArbiter>> {
        self.policy_arbiters.borrow()
    }

    /// Move recovered conflict facts into the same request-owned policy sidecar.
    pub fn adopt_recovered_arbiters(&self, located: &mut [super::LocatedStatement]) {
        self.policy_arbiters.borrow_mut().extend(
            located
                .iter_mut()
                .filter_map(|statement| statement.policy_arbiter.take()),
        );
    }

    fn located(&self) -> Result<&Vec<TokenWithSpan>, &PostgresParseError> {
        self.tokens
            .get_or_init(|| {
                let (separated, columns) =
                    super::distinct_group::prepared_grouping(&self.normalized);
                // Keep comment-sensitive consumers conservative even with aligned spans.
                self.source_positions_preserved
                    .set(matches!(separated, Cow::Borrowed(_)));
                let mut tokens = super::operator_boundary::tokenize_with_location(
                    &PostgreSqlDialect {},
                    &separated,
                )
                .map_err(|error| PostgresParseError {
                    message: error.to_string(),
                })?;
                if !columns.is_empty() {
                    for token in &mut tokens {
                        super::operator_boundary::remap(&mut token.span.start, &columns);
                        super::operator_boundary::remap(&mut token.span.end, &columns);
                    }
                }
                Ok(tokens)
            })
            .as_ref()
    }
}
