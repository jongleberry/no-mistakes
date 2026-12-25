use super::{catalog, columns, relation_groups, CompiledOptions};
use no_mistakes_postgres_engine::{
    PartitionKeyElement, RelationKind, SchemaCatalog, SqlBranchJudgment, SqlResidualReason,
    SqlStatementFileFacts,
};

pub(super) fn judge(
    statement: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> SqlBranchJudgment {
    let Some(catalog) = catalog else {
        return SqlBranchJudgment::abstain(SqlResidualReason::MissingRelationCatalog);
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
                uncertainty.get_or_insert(SqlResidualReason::UnknownRelation);
                continue;
            };
            let key = match &info.partition_key {
                _ if info.relation_kind != RelationKind::PartitionedTable => continue,
                Some(key) if catalog::default_leaf_only_range(key) => continue,
                Some(key) => key,
                None => {
                    uncertainty.get_or_insert(SqlResidualReason::MissingPartitionKeyCatalog);
                    continue;
                }
            };
            if key
                .elements
                .iter()
                .any(|element| matches!(element, PartitionKeyElement::Expression(_)))
            {
                uncertainty.get_or_insert(SqlResidualReason::ExpressionPartitionKey);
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
                                && columns::unqualified_candidate(relation, catalog, column))
                    })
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
