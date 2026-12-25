pub(super) use super::trigger_writes::{
    fires_insert, fires_update, has_update_event, matching_triggers, same_target,
    verify_trigger_target,
};
use super::Catalog;
use no_mistakes_postgres_sql::statement_facts::{
    SqlConflictArbiter, SqlInsertFact, SqlOnConflictAction, SqlOnConflictFact, SqlTriggerFact,
    SqlTriggerPeriod,
};
use std::path::Path;

pub(super) fn judge_guarded_select(
    insert: &SqlInsertFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
) -> Option<String> {
    judge_guarded_select_with_triggers(insert, insert_path, catalog, catalog.triggers.iter())
}

pub(super) fn judge_guarded_select_with_triggers<'a>(
    insert: &SqlInsertFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
    mut triggers: impl Iterator<Item = &'a SqlTriggerFact> + Clone,
) -> Option<String> {
    if let Some(missing) = verify_trigger_target(insert, insert_path, catalog) {
        return Some(missing);
    }
    triggers.find_map(|trigger| {
        if !same_target(trigger, insert, catalog) || trigger.for_each_row || !fires_insert(trigger)
        {
            return None;
        }
        let allowlisted = catalog
            .replay_safe
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&trigger.function));
        (!allowlisted).then(|| {
            format!(
                "statement-level trigger {} fires on every replay",
                trigger.function
            )
        })
    })
}

pub(super) fn judge(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
) -> Option<String> {
    judge_with_triggers(
        insert,
        conflict,
        insert_path,
        catalog,
        catalog.triggers.iter(),
    )
}

pub(super) fn judge_with_triggers<'a>(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
    triggers: impl Iterator<Item = &'a SqlTriggerFact> + Clone,
) -> Option<String> {
    if let Some(missing) = verify_trigger_target(insert, insert_path, catalog) {
        return Some(missing);
    }
    let assigned: Vec<String> = conflict
        .assignments
        .iter()
        .map(|assignment| assignment.column.clone())
        .collect();
    let (mut arbiter_sources, unproven_generated_arbiter) = match catalog.schema_catalog {
        Some(sc) => match super::generated_catalog::arbiter_source_columns(
            insert,
            conflict,
            insert_path,
            catalog.schema,
            sc,
            catalog.replays,
        ) {
            Ok(cols) => (cols, None),
            Err(col) => (Vec::new(), Some(col)),
        },
        None => match super::generated::arbiter_source_columns(
            insert,
            conflict,
            insert_path,
            catalog.schema,
            catalog.replays,
        ) {
            Ok(cols) => (cols, None),
            Err(col) => (Vec::new(), Some(col)),
        },
    };
    if let SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } =
        &conflict.arbiter
    {
        arbiter_sources.extend(columns.iter().cloned());
    }
    let applicable = matching_triggers(triggers, insert, catalog);
    applicable.iter().copied().find_map(|trigger| {
        unsafe_reason(
            trigger,
            insert,
            conflict,
            &assigned,
            catalog,
            (&arbiter_sources, unproven_generated_arbiter.as_deref()),
            applicable.iter().copied(),
        )
    })
}

fn unsafe_reason<'a>(
    trigger: &SqlTriggerFact,
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    assigned: &[String],
    catalog: &Catalog<'_>,
    (arbiter_sources, unproven_arbiter): (&[String], Option<&str>),
    triggers: impl Iterator<Item = &'a SqlTriggerFact> + Clone,
) -> Option<String> {
    let allowlisted = catalog
        .replay_safe
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&trigger.function));
    let is_do_update = conflict.action == SqlOnConflictAction::DoUpdate;
    let update_fires = is_do_update && fires_update(trigger, assigned);
    let writes = super::trigger_writes::written_columns(trigger, catalog);
    let applies = (trigger.for_each_row && (fires_insert(trigger) || update_fires))
        || (!trigger.for_each_row
            && (fires_insert(trigger) || (is_do_update && has_update_event(trigger))));
    if !applies {
        return None;
    }
    if allowlisted && !writes.is_empty() {
        if let Some(column) = unproven_arbiter {
            return Some(format!(
                "cannot prove source columns of generated arbiter {column}"
            ));
        }
        if writes.iter().any(|column| {
            arbiter_sources
                .iter()
                .any(|source| source.eq_ignore_ascii_case(column))
        }) {
            return Some(format!(
                "allowlisted trigger {} writes a conflict-arbiter column",
                trigger.function
            ));
        }
    }
    if !trigger.for_each_row {
        return if allowlisted {
            None
        } else {
            Some(format!(
                "statement-level trigger {} fires on every replay",
                trigger.function
            ))
        };
    }
    if trigger.period == SqlTriggerPeriod::Before && fires_insert(trigger) {
        return if allowlisted {
            None
        } else {
            Some(format!(
                "BEFORE INSERT trigger {} fires before conflict checks",
                trigger.function
            ))
        };
    }
    if !update_fires || allowlisted {
        return None;
    }
    if trigger.period == SqlTriggerPeriod::After
        && super::where_noop::where_proves_noop(conflict, assigned, insert, catalog, triggers)
    {
        return None;
    }
    Some(format!(
        "ON CONFLICT DO UPDATE can re-fire trigger {}",
        trigger.function
    ))
}
