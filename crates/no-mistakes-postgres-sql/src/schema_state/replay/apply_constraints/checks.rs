use crate::schema_state::{SchemaCheckConstraint, SchemaCoverageCategory as Cat, SchemaRelation};
use std::collections::btree_map::Entry;

pub(super) fn insert_check(relation: &mut SchemaRelation, check: SchemaCheckConstraint) {
    match relation.check_constraints.entry(check.name.clone()) {
        Entry::Vacant(entry) => {
            entry.insert(check);
        }
        Entry::Occupied(mut entry) => {
            let existing = entry.get_mut();
            if existing.definition != check.definition || (!existing.validated && check.validated) {
                relation.coverage.mark_unknown(
                    Cat::Constraints,
                    "local CHECK definition conflicts with inherited constraint",
                    &check.provenance,
                );
            } else {
                existing.local = true;
            }
        }
    }
}
