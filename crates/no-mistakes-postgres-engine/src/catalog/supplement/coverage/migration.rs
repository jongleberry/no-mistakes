use crate::catalog::from_state::{format_relation_key, snapshot_from_state};
use crate::catalog::snapshot::{Snapshot, SnapshotIndex};
use no_mistakes_postgres_sql::SchemaState;

pub(in crate::catalog::supplement) fn static_snapshot(
    state: &SchemaState,
    schema: Option<&str>,
) -> Snapshot {
    let mut snapshot = snapshot_from_state(state, schema);
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|schema| owner != schema) {
            continue;
        }
        let key = format_relation_key(owner, name, schema);
        if let Some(table) = snapshot.tables.get_mut(&key) {
            if relation.row_security_provenance.is_none() {
                table.row_security = None;
            }
            for (name, source) in &relation.indexes {
                let name = no_mistakes_postgres_sql::idents::pg_quote_ident(name);
                let Some(index) = table.indexes.get_mut(&name) else {
                    continue;
                };
                index.migration_lookup_proof = relation.coverage.indexes.is_proven()
                    && relation.coverage.columns.is_proven()
                    && completed_index(source);
                index.migration_index_proof =
                    index.migration_lookup_proof && migration_ordering(source);
                index.static_uniqueness = index.constraint_backed;
                withhold_index_state(index);
            }
        }
        if let Some(indexes) = snapshot
            .views
            .get_mut(&key)
            .and_then(|view| view.indexes.as_mut())
        {
            for (name, source) in &relation.indexes {
                let name = no_mistakes_postgres_sql::idents::pg_quote_ident(name);
                if let Some(index) = indexes.get_mut(&name) {
                    record_view_migration_index(index, source);
                }
            }
        }
    }
    snapshot
}

pub(in crate::catalog::supplement) fn record_view_migration_index(
    index: &mut SnapshotIndex,
    source: &no_mistakes_postgres_sql::SchemaIndex,
) {
    index.migration_index_proof = completed_index(source);
    withhold_index_state(index);
}

fn migration_ordering(index: &no_mistakes_postgres_sql::SchemaIndex) -> bool {
    index.predicate.is_none()
        && index.access_method.eq_ignore_ascii_case("btree")
        && index.keys.first().is_some_and(|key| key.ordering_supported)
}

fn completed_index(index: &no_mistakes_postgres_sql::SchemaIndex) -> bool {
    index.proven && index.ast.as_ref().is_none_or(|ast| !ast.concurrently)
}

pub(in crate::catalog::supplement) fn withhold_index_state(index: &mut SnapshotIndex) {
    index.state_unobserved = true;
    index.valid = false;
    index.ready = false;
    index.live = Some(false);
}
