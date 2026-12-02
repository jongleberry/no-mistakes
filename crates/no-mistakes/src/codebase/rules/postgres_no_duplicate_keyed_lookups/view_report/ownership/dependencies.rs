use super::{natural::aliased_peer_owns_column, relation_owns_column, schema_dependency_applies, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{SqlViewKeyCondition, SqlViewKeyDependencies};

pub(super) fn independent(dependencies: &SqlViewKeyDependencies, catalog: Option<&SchemaCatalog>) -> Option<bool> {
    let mut uncertain = false;
    for conditions in dependencies {
        let mut unknown = false;
        let matches = conditions.iter().all(|condition| match applies(condition, catalog) {
            Some(applies) => applies,
            None => {
                unknown = true;
                true
            }
        });
        if matches && !unknown {
            return Some(false);
        }
        uncertain |= matches && unknown;
    }
    (!uncertain).then_some(true)
}

fn applies(condition: &SqlViewKeyCondition, catalog: Option<&SchemaCatalog>) -> Option<bool> {
    match condition {
        SqlViewKeyCondition::Schema(read) => Some(schema_dependency_applies(read, catalog)),
        SqlViewKeyCondition::Column { peer, column, present } => {
            let owns = if peer.column_aliases.is_empty() {
                catalog.and_then(|catalog| relation_owns_column(catalog, &peer.relation, column))
            } else {
                aliased_peer_owns_column(peer, catalog, column)
            };
            owns.map(|owns| owns == *present)
        }
    }
}
