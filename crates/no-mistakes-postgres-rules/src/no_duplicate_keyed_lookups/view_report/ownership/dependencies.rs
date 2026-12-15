use super::{
    catalog_name, natural::aliased_peer_owns_column, relation_owns_column,
    schema_dependency_applies, SchemaCatalog,
};
use no_mistakes_postgres_sql::statement_facts::{
    SqlAliasedViewPeer, SqlViewKeyCondition, SqlViewKeyDependencies,
};
use std::collections::BTreeSet;

pub(super) fn independent(
    dependencies: &SqlViewKeyDependencies,
    catalog: Option<&SchemaCatalog>,
) -> Option<bool> {
    let mut uncertain = false;
    for conditions in dependencies {
        let mut unknown = false;
        let matches = conditions
            .iter()
            .all(|condition| match applies(condition, catalog) {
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
        SqlViewKeyCondition::Unknown => None,
        SqlViewKeyCondition::Schema(read) => Some(schema_dependency_applies(read, catalog)),
        SqlViewKeyCondition::SharedColumn { left, right } => {
            let catalog = catalog?;
            Some(!visible_columns(left, catalog)?.is_disjoint(&visible_columns(right, catalog)?))
        }
        SqlViewKeyCondition::Column {
            peer,
            column,
            present,
        } => {
            let owns = if peer.column_aliases.is_empty() {
                catalog.and_then(|catalog| relation_owns_column(catalog, &peer.relation, column))
            } else {
                aliased_peer_owns_column(peer, catalog, column)
            };
            owns.map(|owns| owns == *present)
        }
    }
}

fn visible_columns(peer: &SqlAliasedViewPeer, catalog: &SchemaCatalog) -> Option<BTreeSet<String>> {
    let relation = catalog_name(catalog, &peer.relation);
    let renamed = peer.column_aliases.len();
    let mut columns: BTreeSet<_> = peer.column_aliases.iter().cloned().collect();
    if let Some(view) = catalog.view_column_layout(&relation) {
        columns.extend(view.iter().skip(renamed).cloned());
    } else {
        let table = catalog.bounded_relation(&relation)?;
        if renamed > 0
            && renamed < table.columns.len()
            && table
                .columns
                .iter()
                .any(|column| column.ordinal_position == 0)
        {
            return None;
        }
        columns.extend(
            table
                .columns
                .iter()
                .skip(renamed)
                .map(|column| column.name.clone()),
        );
    }
    Some(columns)
}
