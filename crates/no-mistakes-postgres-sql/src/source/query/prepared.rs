use super::{
    Collector, CteEnvironment, Locations, PostgresSqlQuery, PostgresSqlQueryClause,
    QuerySpanBounds, Spanned, TokenWithSpan,
};
use crate::source::insert::parsing::CtePredicate;
use sqlparser::ast::Statement;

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
        complete: bool,
    ) {
        let Some(locations) = &self.locations else {
            return;
        };
        if !matches!(
            statement,
            Statement::Query(_)
                | Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Delete(_)
                | Statement::Merge(_)
        ) {
            return;
        }
        let span = statement.span();
        let start = tokens.partition_point(|t| t.span.end <= span.start);
        let tokens = &tokens[start..];
        let tokens = &tokens[..tokens.partition_point(|t| t.span.start < span.end)];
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
        self.facts.push(query);
    }
}
