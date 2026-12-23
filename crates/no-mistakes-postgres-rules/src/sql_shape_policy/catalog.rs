use no_mistakes_postgres_engine::{
    CatalogTable, SqlConflictArbiter, SqlInsertFact, SqlOnConflictAction,
};
use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_part_key};
use std::collections::BTreeSet;

/// Whether `insert` could overwrite a whole row, judged before any table is known.
pub(super) fn may_overwrite_all(insert: &SqlInsertFact) -> bool {
    let Some(conflict) = insert
        .on_conflict
        .as_ref()
        .filter(|conflict| insert.executed && conflict.action == SqlOnConflictAction::DoUpdate)
    else {
        return false;
    };
    let overwritten = |column: &String| insert.overwritten_columns.contains(column);
    match &conflict.arbiter {
        SqlConflictArbiter::Columns(key) => {
            let mut payload = insert
                .target_columns
                .iter()
                .filter(|column| !key.contains(column))
                .peekable();
            !key.is_empty() && payload.peek().is_some() && payload.all(overwritten)
        }
        // The constraint names the key, so only the catalog knows the payload.
        SqlConflictArbiter::Constraint(_) => insert.target_columns.iter().any(overwritten),
        _ => false,
    }
}

pub fn overwrites_all(insert: &SqlInsertFact, table: &CatalogTable) -> bool {
    let Some(conflict) = insert
        .on_conflict
        .as_ref()
        .filter(|_| may_overwrite_all(insert))
    else {
        return false;
    };
    let key = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) => columns.iter().map(String::as_str).collect(),
        SqlConflictArbiter::Constraint(name) => {
            let Some(index) = table.indexes.iter().find(|index| {
                catalog_name_key(&index.name) == relation_part_key(name)
                    && index.constraint_backed
                    && index.unique
                    && index.immediate
                    && index.valid
                    && index.ready
                    && index.live
            }) else {
                return false;
            };
            let Some(columns) = index
                .keys
                .iter()
                .map(|key| key.column.as_deref())
                .collect::<Option<Vec<_>>>()
            else {
                return false;
            };
            columns
        }
        _ => return false,
    };
    if key.is_empty()
        || !key
            .iter()
            .all(|column| table.columns.iter().any(|entry| entry.name == *column))
    {
        return false;
    }

    let mut payload = insert
        .target_columns
        .iter()
        .filter(|column| !key.contains(&column.as_str()))
        .peekable();
    payload.peek().is_some()
        && payload.all(|column| {
            table
                .columns
                .iter()
                .any(|entry| entry.name == *column && entry.generated.is_none())
                && insert.overwritten_columns.contains(column)
        })
}

pub fn different_foreign_targets(table: &CatalogTable, columns: &[String]) -> bool {
    let mut targets = BTreeSet::new();
    for column in columns {
        let mut matching = table.foreign_keys.iter().filter(|key| {
            key.validated && matches!(key.columns.as_slice(), [name] if name == column)
        });
        let Some(key) = matching.next() else {
            return false;
        };
        if matching.any(|other| other.referenced_table != key.referenced_table)
            || !targets.insert(&key.referenced_table)
        {
            return false;
        }
    }
    true
}
