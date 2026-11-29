use crate::types::SqlSchemaFileFacts;
use sqlparser::{
    ast::Statement,
    tokenizer::{Location, TokenWithSpan},
};

enum Transaction {
    Outside,
    Started(usize),
    OneStatement(usize),
    Other,
}

pub(in crate::migration) fn record_transactions(
    facts: &mut SqlSchemaFileFacts,
    statements: &[Statement],
    tokens: &[&[TokenWithSpan]],
    locations: Option<&[Location]>,
) {
    use Transaction::{OneStatement, Other, Outside, Started};

    let mut state = Outside;
    for (index, statement) in statements.iter().enumerate() {
        state = match (state, statement) {
            (
                Outside,
                Statement::StartTransaction {
                    modes,
                    modifier: None,
                    statements,
                    exception: None,
                    has_end_keyword: false,
                    ..
                },
            ) if modes.is_empty() && statements.is_empty() => Started(
                crate::migration::locating::Locations::new(
                    tokens.get(index).copied().unwrap_or_default(),
                )
                .statement_line(
                    statement,
                    locations.and_then(|lines| lines.get(index)).copied(),
                ),
            ),
            (
                Started(line),
                Statement::Query(_)
                | Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Delete(_),
            ) => OneStatement(line),
            (
                OneStatement(line),
                Statement::Commit {
                    chain: false,
                    modifier: None,
                    ..
                },
            ) => {
                facts.single_statement_transactions.push(line);
                Outside
            }
            (Outside, Statement::StartTransaction { .. }) => Other,
            (
                _,
                Statement::Commit {
                    chain: false,
                    modifier: None,
                    ..
                }
                | Statement::Rollback {
                    chain: false,
                    savepoint: None,
                },
            ) => Outside,
            (Outside, _) => Outside,
            (_, _) => Other,
        };
    }
}
