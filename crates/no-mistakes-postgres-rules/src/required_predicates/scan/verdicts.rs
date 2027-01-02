use super::{catalog, columns, CompiledOptions};
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBranchJudgment, SqlRelationPredicateFact, SqlResidualReason,
    SqlStatementFileFacts,
};
mod partition;
enum Obligation<'a> {
    Text(&'a str, &'a str),
    Column(&'a str, &'a str),
    Match(&'a super::super::RequiredMatch),
    PartitionKey,
}

pub struct Obligations<'a> {
    opts: &'a CompiledOptions,
    entries: Vec<(String, Obligation<'a>)>,
}
impl<'a> Obligations<'a> {
    pub fn new(opts: &'a CompiledOptions) -> Self {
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
        for pair in &opts.require_matches {
            obligations.push((pair.check(), Obligation::Match(pair)));
        }
        if opts.partition_keys {
            obligations.push(("partition-key".to_string(), Obligation::PartitionKey));
        }
        Self {
            opts,
            entries: obligations,
        }
    }
    pub fn checks(&self) -> Vec<String> {
        self.entries.iter().map(|(name, _)| name.clone()).collect()
    }
    pub fn judge(
        &self,
        check: &str,
        statement: &SqlStatementFileFacts,
        catalog: Option<&SchemaCatalog>,
    ) -> SqlBranchJudgment {
        let obligation = &self
            .entries
            .iter()
            .find(|(name, _)| name == check)
            .expect("enabled obligation is present")
            .1;
        judge(obligation, statement, self.opts, catalog)
    }
}
fn judge(
    obligation: &Obligation<'_>,
    statement: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> SqlBranchJudgment {
    match obligation {
        Obligation::Text(table, required) => {
            let matches = |found: &str| columns::table_matches(found, table);
            let reads = statement
                .selects
                .iter()
                .filter(|select| {
                    !super::probes::bounded(select, statement, catalog)
                        && select.tables.iter().any(|found| matches(found))
                })
                .map(columns::Read::select);
            let writes = statement
                .updates
                .iter()
                .chain(&statement.deletes)
                .filter(|group| group.iter().any(|relation| matches(&relation.table)))
                .map(|group| columns::Read::write(group));
            let mut result = SqlBranchJudgment::clear();
            for read in reads.chain(writes) {
                match columns::predicate_proof(&read, table, required, catalog) {
                    columns::Proof::Missing => return SqlBranchJudgment::violation(false),
                    columns::Proof::NeedsCatalog => {
                        result =
                            SqlBranchJudgment::abstain(SqlResidualReason::MissingRelationCatalog);
                    }
                    columns::Proof::Present => {}
                }
            }
            result
        }
        Obligation::Column(table, required) => {
            let mut uncertainty = None;
            for relations in relation_groups(statement, catalog) {
                for (index, relation) in relations.iter().enumerate() {
                    if !columns::table_matches(&relation.table, table) {
                        continue;
                    }
                    let Some(catalog) = catalog else {
                        return SqlBranchJudgment::abstain(
                            SqlResidualReason::MissingRelationCatalog,
                        );
                    };
                    if !columns::known_relation(catalog, &relation.table)
                        && catalog.runtime_table_columns(&relation.table).is_none()
                    {
                        uncertainty.get_or_insert(SqlResidualReason::UnknownRelation);
                        continue;
                    }
                    let effective = columns::effective_columns(relations, index, Some(catalog));
                    if !effective.present.contains(*required) {
                        if effective.unresolved_alias
                            || effective.uncertain.contains(*required)
                            || (columns::unqualified_candidate(relation, catalog, required)
                                && columns::unknown_peer(relations, index, catalog))
                        {
                            uncertainty.get_or_insert(SqlResidualReason::UnknownRelationOwner);
                            continue;
                        }
                        return SqlBranchJudgment::violation(false);
                    }
                }
            }
            uncertainty.map_or_else(SqlBranchJudgment::clear, SqlBranchJudgment::abstain)
        }
        Obligation::Match(pair) => super::keys::judge(statement, pair),
        Obligation::PartitionKey => partition::judge(statement, opts, catalog),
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

#[cfg(test)]
mod tests;
