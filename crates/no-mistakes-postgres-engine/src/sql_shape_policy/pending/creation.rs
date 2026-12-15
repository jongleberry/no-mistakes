//! CREATE IF NOT EXISTS guards the whole relation, including LIKE and INHERITS.
use super::{targets, GuardedAdd, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange};

pub(super) enum Decision {
    Skip,
    Apply,
    Uncertain,
}

pub(super) fn decision(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    earlier: &[PendingChange],
    defaults: &[String],
    guarded: &mut GuardedAdd,
    definite: bool,
) -> Decision {
    if change.action == ColumnAction::GuardedAdd {
        guarded.record(change, definite);
        return Decision::Skip;
    }
    if !change.guarded_create {
        return Decision::Apply;
    }
    let decision = table_guard(catalog, change, earlier, defaults);
    if matches!(decision, Decision::Apply) && change.column.is_none() {
        // Follow LIKE or INHERITS to the template's column at creation time.
        guarded.record(change, definite);
    }
    decision
}

fn table_guard(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    earlier: &[PendingChange],
    defaults: &[String],
) -> Decision {
    let Some(schema) = &change.schema else {
        return Decision::Apply;
    };
    // Only the last relation-level change can have filled the vacancy.
    let prior = earlier.iter().rev().find(|item| {
        item.column.is_none()
            && item.table == change.table
            && item.schema.as_ref().is_none_or(|owner| owner == schema)
    });
    let Some(rename) = prior.filter(|item| item.rename.is_some()) else {
        return Decision::Apply;
    };
    if let Some(owner) = super::super::binding::binding(catalog, rename, defaults) {
        return if owner == schema {
            Decision::Skip
        } else {
            Decision::Apply
        };
    }
    if !targets::on_path(rename, defaults, schema) {
        return Decision::Apply;
    }
    // An integer creation leaves only the rename branch to check.
    // A possible boolean creation alone is enough to retain the finding.
    if change.boolean == Some(false) {
        Decision::Skip
    } else {
        Decision::Uncertain
    }
}
