//! Evaluate caller-selected variants with the same read sites and proof as the rule.
use super::{checks, Proof, RequiredMatch};
use crate::required_predicates::matches;
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::{
    statement_facts::SqlLocationDemand,
    statements::{extract_sql_statement_facts_with_policy, StatementPolicySources},
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MatchBatch {
    inputs: Vec<Input>,
    require_matches: Vec<RequiredMatch>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    file_name: String,
    sql: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchReport {
    file_name: String,
    status: Status,
    protected_reads: usize,
    matched_reads: usize,
    violations: Vec<Violation>,
    incomplete_reasons: BTreeSet<Reason>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Violation {
    line: usize,
    check: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    Valid,
    NoProtectedReads,
    Violation,
    Incomplete,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
enum Reason {
    ParseError,
    IncompleteQuery,
    UnprovenMatch,
    NoStatement,
}

pub fn evaluate_matches(request: MatchBatch) -> Result<Vec<MatchReport>> {
    let pairs = matches::compile(Some(&request.require_matches))?;
    ensure!(
        request
            .inputs
            .iter()
            .all(|input| !input.file_name.trim().is_empty()),
        "inputs require a nonempty fileName"
    );
    Ok(request
        .inputs
        .into_par_iter()
        .map(|input| evaluate(input, &pairs))
        .collect())
}

fn evaluate(input: Input, pairs: &[RequiredMatch]) -> MatchReport {
    let facts = extract_sql_statement_facts_with_policy(
        &input.sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_resolved_queries: true,
            ..Default::default()
        },
        false,
    );
    let mut incomplete_reasons = BTreeSet::new();
    if facts.parse_failed || !facts.parse_failures.is_empty() {
        incomplete_reasons.insert(Reason::ParseError);
    } else if facts.statement_kinds.is_empty() && facts.resolved_queries.is_empty() {
        incomplete_reasons.insert(Reason::NoStatement);
    }
    if facts.resolved_queries.iter().any(|query| !query.complete) {
        incomplete_reasons.insert(Reason::IncompleteQuery);
    }
    // A read protected by several pairs counts once and must satisfy them all.
    let mut reads = std::collections::HashMap::new();
    let mut violations = Vec::new();
    for pair in pairs {
        for (site, read, proof) in checks(&facts, pair) {
            *reads.entry(site).or_insert(true) &= proof == Proof::Present;
            match proof {
                Proof::Present => {}
                Proof::Missing => violations.push(Violation {
                    line: read.span.as_ref().map_or(1, |span| span.start.line),
                    check: pair.check(),
                }),
                Proof::Unknown => {
                    incomplete_reasons.insert(Reason::UnprovenMatch);
                }
            }
        }
    }
    let status = if !violations.is_empty() {
        Status::Violation
    } else if !incomplete_reasons.is_empty() {
        Status::Incomplete
    } else if reads.is_empty() {
        Status::NoProtectedReads
    } else {
        Status::Valid
    };
    MatchReport {
        file_name: input.file_name,
        status,
        protected_reads: reads.len(),
        matched_reads: reads.values().filter(|matched| **matched).count(),
        violations,
        incomplete_reasons,
    }
}
