use super::{partition_children, propagate, OccupiedIndexNames, SchemaProvenance};
use crate::extract_migration_facts;
use crate::schema_state::replay::{columns::ReplayContext, replay_file, steps};
use crate::schema_state::SchemaCoverageCategory;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn propagation_reuses_namespace_evidence_until_invalidated() {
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
        0,
        false,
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

    for (schema, table) in [
        ("public", "first_batch"),
        ("public", "second_batch"),
        ("archive", "third_batch"),
    ] {
        let relation = state.relation(schema, table).unwrap();
        let index = &relation.indexes[&format!("{table}_id_idx")];
        assert!(!index.name_uncertain, "{schema}.{table}");
    }
    let public = ("public".into(), "first_batch".into());
    state.relations.get_mut(&public).unwrap().mark_unknown(
        SchemaCoverageCategory::Indexes,
        "uncertain attachment",
        &SchemaProvenance::new("measurement_indexes.sql", 2),
    );
    state.sync_relation_namespace(&public);
    assert!(crate::schema_state::replay::names::namespace_is_uncertain(
        &state, "public"
    ));
    assert!(
        !occupied
            .allocate(&state, &public, Some("id"), "idx", false)
            .expect("no conditional view move")
            .1
    );
    occupied.mark_uncertain("public");
    assert!(
        occupied
            .allocate(&state, &public, Some("id"), "idx", false)
            .expect("no conditional view move")
            .1
    );
    let archive = ("archive".into(), "third_batch".into());
    assert!(
        !occupied
            .allocate(&state, &archive, Some("id"), "idx", false)
            .expect("no conditional view move")
            .1
    );
}
