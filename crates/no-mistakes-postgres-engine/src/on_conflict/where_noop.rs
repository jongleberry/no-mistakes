use super::catalog_schema::relation_key;
use super::form_is_excluded;
use super::trigger::{fires_insert, fires_update};
use super::Catalog;
use crate::statements::form_is_stable;
use no_mistakes_postgres_sql::statement_facts::{
    SqlAssignmentFact, SqlOnConflictFact, SqlTriggerFact,
};

pub(super) fn where_proves_noop<'a>(
    conflict: &SqlOnConflictFact,
    assigned: &[String],
    table: (&str, &str),
    catalog: &Catalog<'_>,
    insert_assignments: &[SqlAssignmentFact],
    triggers: impl Iterator<Item = &'a SqlTriggerFact> + Clone,
) -> bool {
    if conflict.where_proof.disjunctive || assigned.is_empty() {
        return false;
    }
    let target_key = relation_key(table.0, table.1, catalog.schema_catalog);
    assigned.iter().any(|column| {
        let proven = conflict
            .where_proof
            .distinct_from_excluded
            .iter()
            .chain(conflict.where_proof.null_and_excluded_not_null.iter())
            .any(|name| name.eq_ignore_ascii_case(column));
        proven
            && insert_value_is_stable(insert_assignments, column)
            && !rewritten_by_applicable(catalog, &target_key, assigned, column, triggers.clone())
            && conflict.assignments.iter().any(|assignment| {
                assignment.column.eq_ignore_ascii_case(column)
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
    target_key: &str,
    assigned: &[String],
    column: &str,
    mut triggers: impl Iterator<Item = &'a SqlTriggerFact>,
) -> bool {
    triggers.any(|trigger| {
        relation_key(
            &trigger.catalog_table,
            &trigger.table,
            catalog.schema_catalog,
        ) == target_key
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
