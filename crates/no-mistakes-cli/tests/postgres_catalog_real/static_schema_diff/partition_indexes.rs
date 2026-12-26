use super::{parse_migrations, project_catalog, schema_state_fixtures, Database, SchemaState};

const SCHEMA: &str = "partition_index_review";
const INDEX_STATUS: &str =
    "SELECT tbl.relname, idx.relname, coalesce(parent.relname, ''), i.indisvalid
             FROM pg_index i
             JOIN pg_class tbl ON tbl.oid = i.indrelid
             JOIN pg_namespace ns ON ns.oid = tbl.relnamespace
             JOIN pg_class idx ON idx.oid = i.indexrelid
             LEFT JOIN pg_inherits inh ON inh.inhrelid = idx.oid
             LEFT JOIN pg_class parent ON parent.oid = inh.inhparent
             WHERE ns.nspname IN ('partition_index_review', 'partition_attach_review')
             ORDER BY tbl.relname, idx.relname";

#[test]
fn differential_explicit_partition_index_attachment_matches_postgres() {
    let Some(database) = Database::create("diff_partition_index_attachment") else {
        return;
    };
    let dir = schema_state_fixtures().join("ddl-partition-index-review");
    let migrations = parse_migrations(&dir, &["1_unattached.sql", "2_attach.sql"]);
    let pairs: Vec<_> = migrations
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();

    for (position, (path, _)) in pairs.iter().enumerate() {
        database.load(&dir.join(path));
        let state = SchemaState::from_named_files(&pairs[..=position]);
        let projected = project_catalog(path, &state, SCHEMA);
        let postgres = database.query(INDEX_STATUS);
        let rows: Vec<_> = postgres.lines().collect();
        assert_eq!(rows.len(), 3, "{path}: PostgreSQL partition indexes");
        for row in rows {
            let [table, name, parent, valid]: [&str; 4] =
                row.split('|').collect::<Vec<_>>().try_into().unwrap();
            let relation = state.relation(SCHEMA, table).unwrap();
            assert_eq!(relation.indexes.len(), 1, "{path}: {table} index count");
            let index = &relation.indexes[name];
            let index_parent = index
                .partition_of
                .as_ref()
                .map(|(_, _, name)| name.as_str())
                .unwrap_or_default();
            assert_eq!(index_parent, parent, "{path}: {name} index parent");

            let catalog_index = projected
                .table(table)
                .unwrap()
                .indexes
                .iter()
                .find(|index| index.name == name);
            let expected_valid = (valid == "t").then_some(true);
            assert_eq!(
                catalog_index.map(|index| index.valid),
                expected_valid,
                "{path}: {name} validity"
            );
        }
    }
}

#[test]
fn differential_table_attachment_builds_a_complete_partition_index() {
    let Some(database) = Database::create("diff_attach_table_indexes") else {
        return;
    };
    let dir = schema_state_fixtures().join("ddl-partition-index-review");
    let migrations = parse_migrations(&dir, &["6_attach_table.sql"]);
    let pairs: Vec<_> = migrations
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();
    database.load(&dir.join(pairs[0].0));
    let state = SchemaState::from_named_files(&pairs);
    let schema = "partition_attach_review";
    let projected = project_catalog(pairs[0].0, &state, schema);
    let postgres = database.query(INDEX_STATUS);
    assert_eq!(postgres.lines().count(), 4);
    for row in postgres.lines() {
        let [table, name, parent, valid]: [&str; 4] =
            row.split('|').collect::<Vec<_>>().try_into().unwrap();
        let relation = state.relation(schema, table).unwrap();
        let index = &relation.indexes[name];
        let index_parent = index
            .partition_of
            .as_ref()
            .map(|(_, _, name)| name.as_str())
            .unwrap_or_default();
        assert_eq!(index_parent, parent, "{name} index parent");
        if table == "parent_table" {
            let projection = projected.table(table).unwrap();
            assert_eq!(projection.indexes.len(), 1);
            assert_eq!(projection.indexes[0].valid, valid == "t");
        }
    }
}
