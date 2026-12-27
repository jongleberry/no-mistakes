use super::{Arc, Keyword, PreparedSql, SqlDemand, TokenWithSpan};
use no_mistakes_postgres_sql::{
    parse::LocatedStatement, types::SqlUnanalyzableStatement, SqlFunctionCallFact,
};
use sqlparser::{ast::Statement, tokenizer::Location};

pub(super) struct Parsed<'a> {
    pub prepared: PreparedSql<'a>,
    pub statements: Vec<Statement>,
    pub functions: Vec<SqlFunctionCallFact>,
    pub failures: Vec<SqlUnanalyzableStatement>,
    pub failed: bool,
    pub statement_sources: Vec<Option<Arc<[TokenWithSpan]>>>,
    pub statement_complete: Option<Vec<bool>>,
}

#[derive(Default)]
pub(super) struct Recovery {
    pub statement_locations: Vec<Location>,
    pub no_complete_statements: bool,
    pub complete_utility_recovery: bool,
    pub complete_standalone_utility_recovery: bool,
}

impl Recovery {
    pub fn parse<'a>(
        &mut self,
        (source, translated): (&str, &'a mut String),
        mut prepared: PreparedSql<'a>,
        plan: &SqlDemand,
        schema_selected: bool,
        dml_selected: bool,
        explain_selected: bool,
    ) -> Parsed<'a> {
        let Self {
            statement_locations,
            no_complete_statements,
            complete_utility_recovery,
            complete_standalone_utility_recovery,
        } = self;
        // Prefer native SQL so a modulo expression such as id%s stays intact.
        let mut parsed = prepared.parse_policy_with_locations(Some(statement_locations));
        if parsed.is_err() {
            if let Some(sql) = super::super::python_sql::file_parameters(source) {
                *translated = sql;
                let retry = PreparedSql::new(translated);
                statement_locations.clear();
                parsed = retry.parse_policy_with_locations(Some(statement_locations));
                // A failed translation can change native modulo expressions.
                // Recover from the original tokens in that case.
                if parsed.is_ok() {
                    prepared = retry;
                }
            }
        }
        let failed = parsed.is_err();
        let (statements, functions, failures, statement_sources, statement_complete) = match parsed
        {
            Ok(statements) => (statements, Vec::new(), Vec::new(), Vec::new(), None),
            Err(_)
                if !schema_selected
                    && !dml_selected
                    && prepared.statement_head_is_absent(&[Keyword::VACUUM, Keyword::SET]) =>
            {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new(), None)
            }
            Err(_) => {
                statement_locations.clear();
                let recovered =
                    no_mistakes_postgres_sql::parse::parse_postgres_sql_lenient_with_sources(
                        source,
                        prepared.normalized(),
                    );
                *no_complete_statements = plan.postgres_lock_inventory
                    && !recovered
                        .iter()
                        .any(|statement| statement.complete_for_inventory());
                *complete_utility_recovery =
                    dml_selected && LocatedStatement::is_complete_utility_recovery(&recovered);
                *complete_standalone_utility_recovery = explain_selected
                    && LocatedStatement::is_complete_standalone_utility_recovery(&recovered);
                let failures = no_mistakes_postgres_sql::migration::recovery_failures(&recovered);
                let (mut located, functions) =
                    no_mistakes_postgres_sql::parse::partition_function_sources(recovered);
                prepared.adopt_recovered_arbiters(&mut located);
                statement_locations
                    .extend(located.iter().map(|statement| statement.policy_start()));
                let statement_complete = (plan.postgres_grouping
                    || plan.postgres_duplicate_keyed_lookups
                    || plan.postgres_view_uses)
                    .then(|| {
                        located
                            .iter()
                            .map(|statement| statement.complete)
                            .collect::<Vec<_>>()
                    });
                {
                    let sources: Vec<_> = located
                        .iter()
                        .map(|located| {
                            located
                                .source
                                .clone()
                                .or_else(|| located.chunk_tokens.clone())
                        })
                        .collect();
                    (
                        located
                            .into_iter()
                            .map(|located| located.statement)
                            .collect(),
                        functions,
                        failures,
                        sources,
                        statement_complete,
                    )
                }
            }
        };

        Parsed {
            prepared,
            statements,
            functions,
            failures,
            failed,
            statement_sources,
            statement_complete,
        }
    }
}
