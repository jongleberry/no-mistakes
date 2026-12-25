use super::form_is_excluded;
use super::trigger::{fires_insert, fires_update, same_target};
use super::Catalog;
use crate::statements::form_is_stable;
use no_mistakes_postgres_sql::statement_facts::{
    SqlAssignmentFact, SqlInsertFact, SqlOnConflictFact, SqlTriggerFact,
};

pub(super) fn where_proves_noop<'a>(
    conflict: &SqlOnConflictFact,
    assigned: &[String],
    insert: &SqlInsertFact,
    catalog: &Catalog<'_>,
    triggers: impl Iterator<Item = &'a SqlTriggerFact> + Clone,
) -> bool {
    if conflict.where_proof.disjunctive || assigned.is_empty() {
        return false;
    }
    assigned.iter().any(|column| {
        let proven = conflict
            .where_proof
            .distinct_from_excluded
            .iter()
            .chain(conflict.where_proof.null_and_excluded_not_null.iter())
            .any(|name| name.eq_ignore_ascii_case(column));
        proven
            && insert_value_is_stable(&insert.assignments, column)
            && !rewritten_by_applicable(catalog, insert, assigned, column, triggers.clone())
            && conflict.assignments.iter().any(|assignment| {
                assignment.column.eq_ignore_ascii_case(column)
                    && assignment.part.is_none()
                    && form_is_excluded(&assignment.form, column)
            })
    })
}

fn insert_value_is_stable(assignments: &[SqlAssignmentFact], column: &str) -> bool {
    assignments.iter().any(|assignment| {
        assignment.column.eq_ignore_ascii_case(column) && form_is_stable(&assignment.form)
    })
}

fn rewritten_by_applicable<'a>(
    catalog: &Catalog<'_>,
    insert: &SqlInsertFact,
    assigned: &[String],
    column: &str,
    mut triggers: impl Iterator<Item = &'a SqlTriggerFact>,
) -> bool {
    triggers.any(|trigger| {
        same_target(trigger, insert, catalog)
            && mutates_proposed_row(trigger, assigned)
            && catalog.trigger_writes.iter().any(|(name, columns)| {
                name.eq_ignore_ascii_case(&trigger.function)
                    && columns
                        .iter()
                        .any(|written| written.eq_ignore_ascii_case(column))
            })
    })
}

fn mutates_proposed_row(trigger: &SqlTriggerFact, assigned: &[String]) -> bool {
    fires_update(trigger, assigned) || fires_insert(trigger)
}
