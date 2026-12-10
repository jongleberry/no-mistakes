use super::{partition_children, propagate, OccupiedIndexNames, SchemaProvenance};
use crate::extract_migration_facts;
use crate::schema_state::replay::{columns::ReplayContext, replay_file, steps};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn propagation_loads_occupied_name_evidence_once_per_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let fixture = RepoPath::parse(
        "fixtures/postgres/schema-state/ddl-partition-dependencies/11_generated_name_cache.sql",
    )
    .unwrap();
    let sql = std::fs::read_to_string(fixture.to_os_path(root)).unwrap();
    let facts = extract_migration_facts(&sql);
    let mut state = steps::init_state(&[("measurement_indexes.sql", &facts)]);
    replay_file(
        &mut state,
        &mut ReplayContext::default(),
        "measurement_indexes.sql",
        facts.ddl_facts(),
    );
    let children = partition_children(&state);
    let mut occupied = OccupiedIndexNames::default();
    propagate(
        &mut state,
        &("public".into(), "measurements".into()),
        "measurements_lookup".into(),
        &children,
        &mut occupied,
        &SchemaProvenance::new("measurement_indexes.sql", 1),
    );

    assert_eq!(occupied.namespace_loads(), 2);
    for (schema, table) in [
        ("public", "first_batch"),
        ("public", "second_batch"),
        ("archive", "third_batch"),
    ] {
        let relation = state.relation(schema, table).unwrap();
        let index = &relation.indexes[&format!("{table}_id_idx")];
        assert!(!index.name_uncertain, "{schema}.{table}");
    }
    occupied.mark_uncertain("public");
    assert!(
        occupied
            .allocate(
                &state,
                &("public".into(), "first_batch".into()),
                Some("id"),
                "idx",
                false
            )
            .1
    );
    assert_eq!(occupied.namespace_loads(), 2);
}
