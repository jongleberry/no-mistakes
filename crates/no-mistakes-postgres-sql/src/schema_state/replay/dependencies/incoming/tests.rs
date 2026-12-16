use super::SchemaState;
use crate::{extract_migration_facts, statements::work};

#[test]
fn shared_referrer_scans_relations_once_for_the_batch() {
    let sql = include_str!("../../../../../../../test-cases/postgres/replay-batches/cascade.sql");
    let facts = extract_migration_facts(sql);
    work::begin();
    let state = SchemaState::from_named_files(&[("cascade.sql", &facts)]);
    assert_eq!(state.relations.len(), 502);
    assert_eq!(work::finish().referrer_relations, state.relations.len());
}

#[test]
fn empty_target_batch_skips_referrers() {
    let sql = include_str!("../../../../../../../test-cases/postgres/replay-batches/cascade.sql");
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("cascade.sql", &facts)]);
    work::begin();
    let _invalidate = super::incoming_by_target(&state, []);
    assert_eq!(work::finish().referrer_relations, 0);
}
