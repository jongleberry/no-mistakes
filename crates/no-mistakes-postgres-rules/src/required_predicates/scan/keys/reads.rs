use super::{Query, Relation};
use no_mistakes_postgres_sql::source::PostgresSqlQueryStatementKind as Statement;
use std::collections::BTreeSet;

pub(super) fn targets(query: &Query) -> BTreeSet<usize> {
    let mut targets = BTreeSet::new();
    for statement in &query.nested_statements {
        match &statement.facts {
            Statement::Update { update } => targets.extend(&update.target_relation_ids),
            Statement::Delete { delete } => targets.extend(&delete.target_relation_ids),
            Statement::Merge { merge } => targets.extend(&merge.target_relation_ids),
            Statement::Insert { .. } => {
                // INSERT inputs have their own scope. Only the target is registered here.
                targets.extend(
                    query
                        .relations
                        .iter()
                        .filter(|r| r.scope_id == statement.query_scope_id)
                        .map(|r| r.id),
                );
            }
            Statement::Unsupported { .. } => {}
        }
    }
    targets
}

pub(super) fn reachable(query: &Query, relation: &Relation) -> bool {
    query.scopes[relation.scope_id]
        .cte_definition_id
        .is_none_or(|id| query.ctes[id].used)
}
