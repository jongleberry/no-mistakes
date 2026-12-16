mod creation;
mod guarded;
use super::{relation_part_key, relation_suffix_key, CatalogTable, PendingDdl, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::ColumnAction;
mod targets;
use guarded::GuardedAdd;

pub(super) enum ColumnType<'a> {
    Source(&'a str),
    Known(bool),
    PossibleBoolean,
    Unknown(Option<&'a str>),
}

pub(super) fn last_change<'a>(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    read_name: &str,
    column: &str,
    pending: &'a PendingDdl,
    defaults: &[String],
    replayed: bool,
) -> Option<ColumnType<'a>> {
    // A schema-less catalog can return a bare key for a qualified read.
    let bare = relation_suffix_key(read_name) == read_name;
    let mut name = std::borrow::Cow::Borrowed(if bare { table.name.as_str() } else { read_name });
    let mut uncertain = false;
    let mut unknown_column_type = false;
    let mut source = None;
    let mut saved = None;
    let mut guarded = GuardedAdd::new(replayed);
    let start = if replayed { pending.committed_len } else { 0 };
    // A guarded read can need an earlier committed declaration. Stop at
    // the transaction boundary for ordinary reads, as before.
    let mut changes = pending.changes.iter().rev().peekable();
    while changes.len() > start || guarded.active() {
        // A LIKE copy made before the reset can still see its old source.
        if pending.temporary_resets.contains(&changes.len()) && name.starts_with("pg_temp.") {
            return Some(ColumnType::PossibleBoolean);
        }
        let Some(change) = changes.next() else { break };
        let wanted = source.unwrap_or(column);
        if !guarded.relevant(change, wanted) {
            continue;
        }
        let prior = &pending.changes[..changes.len()];
        let owner = super::binding::binding_at(catalog, change, defaults, prior);
        let Some(definite) = targets::target(
            catalog,
            guarded.relation(catalog, table, &name),
            &name,
            change,
            owner,
            (
                defaults,
                bare && pending.implicit_path,
                pending.changes.as_slice(),
            ),
            !(replayed && guarded.active()),
        ) else {
            continue;
        };
        let history = creation::History {
            catalog,
            earlier: &pending.changes[..change.guarded_create_start.unwrap_or(changes.len())],
            defaults,
            replayed,
        };
        match history.decision(change, owner, wanted, &mut guarded, definite, &name) {
            creation::Decision::Skip => continue,
            creation::Decision::Uncertain => return Some(ColumnType::PossibleBoolean),
            creation::Decision::Apply => {}
        }
        if guarded.may_survive(change, definite, &name) {
            // The added branch is integer. Check the surviving branch too.
            uncertain = true;
            continue;
        }
        if let Some(origin) = guarded.copy_source(change, definite, &history) {
            name = origin;
            continue;
        }
        if let Some(result) = guarded.boundary(change, wanted, definite, unknown_column_type) {
            return Some(result);
        }
        if let Some(rename) = &change.rename {
            if change.column.is_none() {
                // Only a source in the same schema can fill a dropped name.
                // Follow that branch without trusting the old catalog type.
                let candidate = targets::replacement(catalog, &name, change, defaults);
                let owner = match (owner, candidate.as_ref()) {
                    (None, Some((schema, true))) => {
                        uncertain = true;
                        Some(schema.as_str())
                    }
                    (None, Some((_, false))) => continue,
                    _ if !definite => return Some(ColumnType::Unknown(saved)),
                    _ => owner,
                };
                // RENAME emits adjacent source and destination records. The
                // source frees the old name only for an independent lookup.
                changes.next_if(|paired| paired.action == ColumnAction::RenameSource);
                name = source_name(owner, &rename.source);
                guarded.follow(follow_replacement(
                    catalog,
                    table,
                    &name,
                    candidate.is_some(),
                ));
                continue;
            }
            if !definite {
                uncertain = true;
                if table
                    .columns
                    .iter()
                    .any(|c| c.name == source.unwrap_or(column) && c.data_type == "boolean")
                {
                    return Some(ColumnType::PossibleBoolean);
                }
            }
            source = Some(rename.source.as_str());
            if !replayed || rename.committed.get().is_none() {
                saved = source;
            } else if !table
                .columns
                .iter()
                .any(|candidate| candidate.name == column)
            {
                // The replay path and rule path can bind different tables.
                uncertain = true;
                saved = source;
            }
            continue;
        }
        if let Some(result) = mutation(change, definite, &mut uncertain, &mut unknown_column_type) {
            return Some(result);
        }
    }
    if let Some(result) = guarded.catalog(
        catalog,
        table,
        &name,
        source.unwrap_or(column),
        unknown_column_type,
    ) {
        return Some(result);
    }
    if uncertain {
        Some(ColumnType::Unknown(saved))
    } else {
        saved.map(ColumnType::Source)
    }
}

fn mutation(
    change: &no_mistakes_postgres_sql::statement_facts::PendingChange,
    definite: bool,
    uncertain: &mut bool,
    unknown_column_type: &mut bool,
) -> Option<ColumnType<'static>> {
    // An ambiguous mutation may have missed this table. Keep looking for
    // an earlier boolean addition or conversion absent from the catalog.
    match (definite, change.boolean) {
        (true, Some(value)) if !*uncertain => return Some(ColumnType::Known(value)),
        (_, Some(true)) => return Some(ColumnType::PossibleBoolean),
        // A possible integer write cannot undo a definite integer type.
        // A later unknown column type can, even for an integer catalog entry.
        (true, Some(false)) if !*unknown_column_type => return Some(ColumnType::Known(false)),
        (true, Some(false)) => return Some(ColumnType::PossibleBoolean),
        _ => {
            *unknown_column_type |= change.column.is_some() && change.boolean.is_none();
            *uncertain = true;
        }
    }
    None
}

fn source_name<'a>(owner: Option<&str>, source: &'a str) -> std::borrow::Cow<'a, str> {
    match owner {
        Some(schema) if relation_suffix_key(source) == source => {
            format!("{}.{source}", relation_part_key(schema)).into()
        }
        _ => source.into(),
    }
}

// A locally filled destination can lack columns even when the catalog
// supplies the exact source. Follow that source through earlier mutations.
fn follow_replacement(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    name: &str,
    vacant: bool,
) -> bool {
    vacant
        || table.columns.is_empty()
            && relation_suffix_key(name) != name
            && catalog.has_exact_relation(name)
}
