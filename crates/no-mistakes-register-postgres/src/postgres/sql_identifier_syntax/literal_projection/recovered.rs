use super::super::{Input, Span};
use crate::postgres::SqlStatementFileFacts;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use std::{collections::BTreeMap, sync::Arc};

type Key = (super::super::helper_recovery::ApplicationKey, Span);
pub type RecoveredStatements = BTreeMap<Key, Vec<Result<Arc<SqlStatementFileFacts>, ()>>>;
pub type RawStatements = BTreeMap<Key, Vec<Arc<SqlStatementFileFacts>>>;

/// Preserve partial facts for policy findings; invalid SQL never becomes a clear proof.
pub fn raw_statements(file: &CheckFileFacts) -> &RawStatements {
    file.postgres_for_policy().sql_identifier_syntax.recovered_raw.get_or_init(|| {
        let mut recovered = BTreeMap::new();
        let mut parsed = BTreeMap::<String, Arc<SqlStatementFileFacts>>::new();
        for application in file.postgres().sql_identifier_syntax.application_keys() {
            let Some(calls) = file.postgres().sql_identifier_syntax.calls_for(&application) else { continue; };
            for call in calls {
                let Input::Recovered(value) = &call.input else { continue; };
                recovered.entry((application.clone(), call.span)).or_insert_with(|| {
                    value.alternatives.iter().map(|sql| {
                        parsed.entry(sql.sql.clone()).or_insert_with(|| {
                            if let Some(observer) = no_mistakes_core::diagnostics::current() {
                                observer.increment("postgres.low.recovered_parses", 1);
                            }
                            let facts = crate::postgres::statements::extract_sql_statement_facts_with_json_writes(
                                &sql.sql, false, Some(&[]), crate::postgres::statement_facts::SqlLocationDemand::Full, false, super::super::statement_policy::direct::probe_demand(file), false);
                            Arc::new(facts)
                        }).clone()
                    }).collect()
                });
            }
        }
        recovered
    })
}

/// The older specialized policies retain their invalid-input contract.
pub fn recovered_statements(file: &CheckFileFacts) -> &RecoveredStatements {
    file.postgres_for_policy()
        .sql_identifier_syntax
        .recovered_statements
        .get_or_init(|| {
            if !rich(file) {
                return legacy(file);
            }
            raw_statements(file)
                .iter()
                .map(|(key, statements)| {
                    (
                        key.clone(),
                        statements
                            .iter()
                            .map(|facts| {
                                if facts.parse_failed {
                                    Err(())
                                } else {
                                    Ok(Arc::clone(facts))
                                }
                            })
                            .collect(),
                    )
                })
                .collect()
        })
}

fn rich(file: &CheckFileFacts) -> bool {
    file.postgres()
        .sql_identifier_syntax
        .low_applications
        .iter()
        .any(|(_, rule, _)| super::super::statement_policy::supports(rule))
}

// Keep the original specialized-only memory shape: no raw map or retained invalid payloads.
fn legacy(file: &CheckFileFacts) -> RecoveredStatements {
    let mut recovered = BTreeMap::new();
    let mut parsed = BTreeMap::<String, Result<Arc<SqlStatementFileFacts>, ()>>::new();
    for application in file.postgres().sql_identifier_syntax.application_keys() {
        let Some(calls) = file
            .postgres()
            .sql_identifier_syntax
            .calls_for(&application)
        else {
            continue;
        };
        for call in calls {
            let Input::Recovered(value) = &call.input else {
                continue;
            };
            recovered.entry((application.clone(), call.span)).or_insert_with(|| {
                value.alternatives.iter().map(|sql| {
                    parsed.entry(sql.sql.clone()).or_insert_with(|| {
                        if let Some(observer) = no_mistakes_core::diagnostics::current() {
                            observer.increment("postgres.low.recovered_parses", 1);
                        }
                        let facts = crate::postgres::statements::extract_sql_statement_facts_with_bounds(&sql.sql, false);
                        if facts.parse_failed { Err(()) } else { Ok(Arc::new(facts)) }
                    }).clone()
                }).collect()
            });
        }
    }
    recovered
}
