use super::{copy_foreign_keys, Cat, RelationKey, SchemaProvenance, SchemaState};

pub(super) fn inherit_partition_facts(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    provenance: &SchemaProvenance,
) {
    copy_foreign_keys(state, parent, child, provenance);
    super::super::super::auxiliary::clone_partition_triggers(state, parent, child);
    let parent_coverage = state.relations[parent].coverage.clone();
    let parent_checks: Vec<_> = state.relations[parent]
        .check_constraints
        .keys()
        .cloned()
        .collect();
    let relation = state.relations.get_mut(child).expect("existing partition");
    for check in relation.check_constraints.values_mut() {
        if parent_checks.contains(&check.name) {
            check.local = false;
            check.inheritance_count = 1;
        }
    }
    relation
        .coverage
        .inherit_constraint_gaps(&parent_coverage, provenance);
    let reason = "attached parent facts are unproven";
    relation
        .coverage
        .copy_columns_gap(Some(&parent_coverage), reason, provenance);
    let mut sync_indexes = false;
    for category in [Cat::Indexes, Cat::Triggers] {
        if !parent_coverage.category(category).is_proven() {
            relation.mark_unknown(category, reason, provenance);
            sync_indexes |= category == Cat::Indexes;
        }
    }
    if sync_indexes {
        state.sync_relation_namespace(child);
    }
}
