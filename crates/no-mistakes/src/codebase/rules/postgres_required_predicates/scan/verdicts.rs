use super::{catalog, columns, CompiledOptions};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    record_sql_policy_verdicts, EmbeddedSqlFileFacts, PartitionKeyElement, RelationKind,
    SchemaCatalog, SqlBranchJudgment, SqlRelationPredicateFact, SqlStatementFileFacts,
};
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

enum Obligation<'a> {
    Text(&'a str, &'a str),
    Column(&'a str, &'a str),
    PartitionKey,
}

pub(super) fn record(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: Option<&SchemaCatalog>,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<()> {
    let mut obligations = Vec::new();
    for relation in &opts.relations {
        for required in &relation.require {
            obligations.push((
                format!("relation:{}:predicate:{required}", relation.table),
                Obligation::Text(&relation.table, required.as_str()),
            ));
        }
        for required in &relation.require_columns {
            obligations.push((
                format!("relation:{}:column:{}", relation.table, required.configured),
                Obligation::Column(&relation.table, &required.name),
            ));
        }
    }
    if opts.partition_keys {
        obligations.push(("partition-key".to_string(), Obligation::PartitionKey));
    }
    let checks = obligations
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    for file in embedded {
        record_sql_policy_verdicts(
            crate::codebase::postgres::SqlPolicyVerdictContext {
                facts,
                embedded: file,
                statements: facts.postgres_statements(&file.path, Some(&opts.embedded))?,
            },
            super::super::RULE_ID,
            &relative_slash_path(root, &file.path),
            &opts.embedded,
            &checks,
            opts.advise_unanalyzable,
            |check, _, statement| {
                let obligation = &obligations
                    .iter()
                    .find(|(name, _)| name == check)
                    .expect("enabled obligation is present")
                    .1;
                judge(obligation, statement, opts, catalog)
            },
        );
    }
    Ok(())
}

fn judge(
    obligation: &Obligation<'_>,
    statement: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> SqlBranchJudgment {
    match obligation {
        Obligation::Text(table, required) => {
            if statement.selects.iter().any(|select| {
                !super::probes::bounded(select, statement, catalog)
                    && select
                        .tables
                        .iter()
                        .any(|found| found.eq_ignore_ascii_case(table))
                    && !columns::contains_predicate(&select.predicate_sql, required)
            }) {
                SqlBranchJudgment::violation(false)
            } else {
                SqlBranchJudgment::clear()
            }
        }
        Obligation::Column(table, required) => {
            let mut uncertainty = None;
            for relations in relation_groups(statement, catalog) {
                for (index, relation) in relations.iter().enumerate() {
                    if !columns::table_matches(&relation.table, table) {
                        continue;
                    }
                    let Some(catalog) = catalog else {
                        return SqlBranchJudgment::abstain("missing-relation-catalog");
                    };
                    if !columns::known_relation(catalog, &relation.table) {
                        uncertainty.get_or_insert("unknown-relation");
                        continue;
                    }
                    let effective = columns::effective_columns(relations, index, Some(catalog));
                    if !effective.present.contains(*required) {
                        if effective.unresolved_alias
                            || effective.uncertain.contains(*required)
                            || (columns::unqualified_candidate(relation, catalog, required)
                                && columns::unknown_peer(relations, index, catalog))
                        {
                            uncertainty.get_or_insert("unknown-relation-owner");
                            continue;
                        }
                        return SqlBranchJudgment::violation(false);
                    }
                }
            }
            uncertainty.map_or_else(SqlBranchJudgment::clear, SqlBranchJudgment::abstain)
        }
        Obligation::PartitionKey => {
            let Some(catalog) = catalog else {
                return SqlBranchJudgment::abstain("missing-relation-catalog");
            };
            let mut uncertainty = None;
            for relations in relation_groups(statement, Some(catalog)) {
                for (index, relation) in relations.iter().enumerate() {
                    if columns::exempt(&relation.table, &opts.partition_key_exemptions) {
                        continue;
                    }
                    let Some(info) = catalog.relation(&relation.table) else {
                        if columns::known_relation(catalog, &relation.table) {
                            continue;
                        }
                        uncertainty.get_or_insert("unknown-relation");
                        continue;
                    };
                    let key = match &info.partition_key {
                        _ if info.relation_kind != RelationKind::PartitionedTable => continue,
                        Some(key) if catalog::default_leaf_only_range(key) => continue,
                        Some(key) => key,
                        None => {
                            uncertainty.get_or_insert("missing-partition-key-catalog");
                            continue;
                        }
                    };
                    if key
                        .elements
                        .iter()
                        .any(|element| matches!(element, PartitionKeyElement::Expression(_)))
                    {
                        uncertainty.get_or_insert("expression-partition-key");
                        continue;
                    }
                    let effective = columns::effective_columns(relations, index, Some(catalog));
                    let missing: Vec<_> = key
                        .elements
                        .iter()
                        .filter_map(catalog::column_element)
                        .filter(|column| !effective.present.contains(*column))
                        .collect();
                    if !missing.is_empty() {
                        let unknown_peer = columns::unknown_peer(relations, index, catalog);
                        if effective.unresolved_alias
                            || missing.iter().all(|column| {
                                effective.uncertain.contains(*column)
                                    || (unknown_peer
                                        && columns::unqualified_candidate(
                                            relation, catalog, column,
                                        ))
                            })
                        {
                            uncertainty.get_or_insert("unknown-relation-owner");
                            continue;
                        }
                        return SqlBranchJudgment::violation(false);
                    }
                }
            }
            uncertainty.map_or_else(SqlBranchJudgment::clear, SqlBranchJudgment::abstain)
        }
    }
}

fn relation_groups<'a>(
    statement: &'a SqlStatementFileFacts,
    catalog: Option<&SchemaCatalog>,
) -> Vec<&'a [SqlRelationPredicateFact]> {
    statement
        .selects
        .iter()
        .filter(|select| !super::probes::bounded(select, statement, catalog))
        .map(|select| select.relations.as_slice())
        .chain(statement.updates.iter().map(Vec::as_slice))
        .chain(statement.deletes.iter().map(Vec::as_slice))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
