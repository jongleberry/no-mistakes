use super::{
    Collector, CteEnvironment, Locations, PostgresSqlQuery, PostgresSqlQueryClause,
    QuerySpanBounds, Spanned, TokenWithSpan,
};
use crate::source::insert::parsing::CtePredicate;
use sqlparser::ast::{CopySource, DeclareType, Query, Statement};
use sqlparser::tokenizer::{Location, Span};

impl<'a, 's> Collector<'a, 's> {
    pub(super) fn new(
        locations: &'a Locations<'s>,
        tokens: &'a [TokenWithSpan],
        cte_predicates: &'a [CtePredicate],
    ) -> Self {
        Collector {
            locations,
            tokens,
            facts: PostgresSqlQuery {
                complete: true,
                ..Default::default()
            },
            states: Vec::new(),
            depth: 0,
            not_depth: 0,
            insert_source: false,
            read_proofs: false,
            span_bounds: QuerySpanBounds::new(tokens, locations),
            expression_delimiters: crate::source::insert::spans::locate_delimiters(
                &crate::source::insert::spans::delimiters(tokens),
                locations,
            ),
            cte_predicates,
        }
    }
    pub(super) fn finish(mut self, executed: bool) -> PostgresSqlQuery {
        self.finish_ctes(executed);
        self.facts
            .nested_statements
            .sort_by_key(|statement| statement.span.as_ref().map(|span| span.start.offset));
        for (ordinal, statement) in self.facts.nested_statements.iter_mut().enumerate() {
            statement.ordinal = ordinal;
        }
        self.facts
    }
}

/// Project the shared query facts directly from the statement pass's AST and tokens.
pub(crate) struct ResolvedQueries<'a> {
    locations: Option<Locations<'a>>,
    pub(crate) facts: Vec<PostgresSqlQuery>,
}
impl<'a> ResolvedQueries<'a> {
    pub(crate) fn new(sql: &'a str, enabled: bool) -> Self {
        Self {
            locations: enabled.then(|| Locations::new(sql)),
            facts: Vec::new(),
        }
    }

    pub(crate) fn collect(
        &mut self,
        statement: &Statement,
        tokens: &[TokenWithSpan],
        start: Option<&Location>,
        complete: bool,
    ) {
        let Some(locations) = &self.locations else {
            return;
        };
        let contained = |query: &Query, fallback: Span| {
            let mut collector = Collector::new(locations, token_slice(tokens, query.span()), &[]);
            collector.read_proofs = true;
            collector.root(query);
            let mut facts = collector.finish(true);
            // sqlparser gives TABLE bodies no span. Preserve any computed query
            // bounds and anchor only a missing root at its containing statement.
            let root = &mut facts.scopes[0];
            if root.span.is_none() {
                root.span = locations.span(fallback);
            }
            facts.complete &= complete;
            facts
        };
        match statement {
            Statement::Query(_)
            | Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
            | Statement::Merge(_) => {
                Self::statement_facts(&mut self.facts, statement, tokens, complete, locations);
            }
            Statement::CreateTable(create) => {
                if let Some(query) = &create.query {
                    self.facts.push(contained(query, create.name.span()));
                }
            }
            Statement::CreateView(view) => {
                self.facts.push(contained(&view.query, view.name.span()));
            }
            Statement::Copy {
                source: CopySource::Query(query),
                to: true,
                ..
            } => {
                let source = start.and_then(|start| {
                    let index = tokens.partition_point(|token| token.span.start < *start);
                    tokens.get(index)
                });
                let span = source.map_or_else(Span::empty, |token| token.span);
                self.facts.push(contained(query, span));
            }
            Statement::Declare { stmts, .. } => {
                for declare in stmts {
                    let span = declare
                        .names
                        .first()
                        .map_or_else(|| statement.span(), |name| name.span);
                    match &declare.for_query {
                        Some(query) => self.facts.push(contained(query, span)),
                        None if matches!(&declare.declare_type, Some(DeclareType::Cursor)) => {
                            Self::incomplete_contained(&mut self.facts, span, locations);
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn statement_facts(
        facts: &mut Vec<PostgresSqlQuery>,
        statement: &Statement,
        tokens: &[TokenWithSpan],
        complete: bool,
        locations: &Locations<'_>,
    ) {
        let span = statement.span();
        let tokens = token_slice(tokens, span);
        let mut collector = Collector::new(locations, tokens, &[]);
        collector.read_proofs = true;
        match statement {
            Statement::Query(query) => collector.root(query),
            _ => {
                let scope = collector.scope(
                    None,
                    None,
                    PostgresSqlQueryClause::Root,
                    None,
                    locations.span(span),
                );
                collector.statement(statement, scope, &CteEnvironment::new());
            }
        }
        let mut query = collector.finish(true);
        query.complete &= complete;
        facts.push(query);
    }

    fn incomplete_contained(
        facts: &mut Vec<PostgresSqlQuery>,
        span: Span,
        locations: &Locations<'_>,
    ) {
        let mut collector = Collector::new(locations, &[], &[]);
        collector.read_proofs = true;
        let scope = collector.scope(
            None,
            None,
            PostgresSqlQueryClause::Root,
            None,
            locations.span(span),
        );
        collector.unsupported(
            scope,
            PostgresSqlQueryClause::Other,
            "contained query",
            span,
        );
        let mut query = collector.finish(true);
        query.complete = false;
        facts.push(query);
    }
}

fn token_slice(tokens: &[TokenWithSpan], span: Span) -> &[TokenWithSpan] {
    let start = tokens.partition_point(|token| token.span.end <= span.start);
    let tokens = &tokens[start..];
    &tokens[..tokens.partition_point(|token| token.span.start < span.end)]
}
