//! Key matches use query-local relation IDs, never textual predicate fragments.
use super::super::RequiredMatch;
use super::{sql_finding, CompiledOptions, Finding};
use no_mistakes_postgres_engine::{
    statements::SqlFactSite, SqlBranchJudgment, SqlResidualReason, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::{
    idents::{relation_part_key, relation_suffix_key},
    source::{
        PostgresSqlQuery as Query, PostgresSqlQueryRelation as Relation,
        PostgresSqlQueryRelationKind as Kind,
    },
};
pub(super) mod batch;
mod proof;
mod reads;
use proof::Proof;

fn table_matches(relation: &Relation, expected: &str) -> bool {
    relation.kind == Kind::Table
        && relation.name.as_ref().is_some_and(|name| {
            let actual = name
                .parts
                .iter()
                .map(|p| relation_part_key(&p.identity))
                .collect::<Vec<_>>()
                .join(".");
            actual == expected
                || relation_suffix_key(&actual) == expected
                || actual == relation_suffix_key(expected)
        })
}

fn query_checks<'a>(
    index: usize,
    query: &'a Query,
    pair: &'a RequiredMatch,
) -> impl Iterator<Item = (SqlFactSite, &'a Relation, Proof)> {
    let targets = reads::targets(query);
    query
        .relations
        .iter()
        .filter(move |read| {
            query.complete
                && !targets.contains(&read.id)
                && reads::reachable(query, read)
                && table_matches(read, &pair.source_table)
        })
        .map(move |read| {
            (
                SqlFactSite::QueryRelation(index, read.id),
                read,
                proof::check(query, read, pair),
            )
        })
}

fn checks<'a>(
    facts: &'a SqlStatementFileFacts,
    pair: &'a RequiredMatch,
) -> impl Iterator<Item = (SqlFactSite, &'a Relation, Proof)> {
    facts
        .resolved_queries
        .iter()
        .enumerate()
        .flat_map(move |(index, query)| query_checks(index, query, pair))
}

pub(super) fn judge(facts: &SqlStatementFileFacts, pair: &RequiredMatch) -> SqlBranchJudgment {
    match checks(facts, pair)
        .map(|(_, _, proof)| proof)
        .chain(
            facts
                .resolved_queries
                .iter()
                .filter(|q| !q.complete)
                .map(|_| Proof::Unknown),
        )
        .min()
    {
        Some(Proof::Missing) => SqlBranchJudgment::violation(false),
        Some(Proof::Unknown) => SqlBranchJudgment::abstain(SqlResidualReason::UnknownRelationOwner),
        _ => SqlBranchJudgment::clear(),
    }
}

pub(super) fn findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    opts: &CompiledOptions,
) -> Vec<(SqlFactSite, Finding)> {
    let mut findings = Vec::new();
    for pair in &opts.require_matches {
        for (index, query) in facts.resolved_queries.iter().enumerate() {
            if query.complete {
                continue;
            }
            let line = query
                .scopes
                .first()
                .and_then(|scope| scope.span.as_ref())
                .map_or(facts.origin_line.max(1), |span| span.start.line);
            findings.push((
                SqlFactSite::ResolvedQuery(index),
                Finding {
                    finding: sql_finding(file, line, "incomplete query", None, None),
                    uncertain_subcheck: Some(super::check::owner_gap(pair.check())),
                },
            ));
        }
        for (site, read, proof) in checks(facts, pair) {
            if proof == Proof::Present {
                continue;
            }
            let alias = read.alias.as_ref().map_or_else(
                || relation_suffix_key(&pair.source_table).to_owned(),
                |alias| relation_part_key(&alias.identity),
            );
            let key = format!("{alias}.{}", pair.source_column);
            let line = read
                .span
                .as_ref()
                .map_or(facts.origin_line.max(1), |span| span.start.line);
            let finding = sql_finding(
                file,
                line,
                &format!(
                    "read of {} as {alias} must match {key} = {}.{}",
                    pair.source_table, pair.table, pair.column
                ),
                Some(&pair.source_table),
                Some(key),
            );
            findings.push((
                site,
                Finding {
                    finding,
                    uncertain_subcheck: (proof == Proof::Unknown)
                        .then(|| super::check::owner_gap(pair.check())),
                },
            ));
        }
    }
    findings
}
