use super::table_categories::fill;
use crate::catalog::from_state::normalize_type;
use crate::catalog::snapshot::SnapshotTable;
use no_mistakes_postgres_sql::idents::pg_quote_ident;
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_postgres_sql::SchemaRelation;
use std::collections::BTreeMap;

pub(in crate::catalog::supplement::shape) mod inputs;
// A replay-proven column missing from the snapshot means the catalog predates
// the migration: it is not final evidence for this table. A type the two sides
// spell differently contradicts the snapshot the same way — replay may have
// applied a later static type change the saved rows predate.
pub(super) fn ordering_stale(
    observed: &SnapshotTable,
    relation: &SchemaRelation,
    schema: Option<&str>,
    deparse_schema: Option<&str>,
) -> bool {
    let Some(columns) = observed.columns.as_ref() else {
        return false;
    };
    relation
        .columns_known_to_replay()
        .any(|(_, column)| match columns.get(&column.name) {
            None => true,
            Some(row) => {
                let replayed = crate::catalog::from_state::convert_column(column, 0, schema);
                !same_type_identity(
                    &replayed.data_type,
                    &row.data_type,
                    column.enum_type.as_ref(),
                    deparse_schema,
                )
            }
        })
}

// The catalog extraction renders types through its own search path, so the
// same user-defined type may appear bare there (`mood`) while replay renders
// it schema-qualified (`public.mood`) without a configured replay schema.
// Text equality alone would treat that identical type as a contradiction and
// discard usable ordering evidence. When replay knows the type identity (an
// enum), accept either spelling of the same identity; a qualified catalog
// spelling naming a different schema still contradicts. A bare user-defined
// spelling binds to the schema the generator deparsed against, not to just
// any schema: a stale snapshot can carry the same bare name for a type replay
// now knows in another schema, and accepting it would clear the strict gap
// the contradiction should preserve.
fn same_type_identity(
    replayed: &str,
    row: &str,
    enum_type: Option<&(String, String)>,
    deparse_schema: Option<&str>,
) -> bool {
    if normalize_type(replayed) == normalize_type(row) {
        return true;
    }
    let Some((owner, name)) = enum_type else {
        return false;
    };
    let array = if replayed.ends_with("[]") { "[]" } else { "" };
    let qualified = format!("{}.{}{array}", pg_quote_ident(owner), pg_quote_ident(name));
    let row = normalize_type(row);
    if row == normalize_type(&qualified) {
        return true;
    }
    // A bare user-defined spelling means the type owned by the schema the
    // generator deparsed against, not just any schema: a stale snapshot can
    // carry the same bare name for a type replay now knows in another schema.
    deparse_schema.is_some_and(|scope| scope == owner)
        && row == normalize_type(&format!("{}{array}", pg_quote_ident(name)))
}

pub(super) fn resolve_ordering(
    key: &(String, String),
    relation: &SchemaRelation,
    observed: &SnapshotTable,
    schema: Option<&str>,
    deparse_schema: Option<&str>,
    resolved: &mut BTreeMap<(String, String), std::collections::BTreeSet<Category>>,
) {
    let stale = ordering_stale(observed, relation, schema, deparse_schema);
    for category in [Category::Columns, Category::Indexes] {
        if !relation.coverage.category(category).is_proven()
            && !relation.coverage.category(category).is_mutation_unknown()
            && !stale
            && (category != Category::Columns || observed.columns.is_some())
            && !resolved.get(key).is_some_and(|set| set.contains(&category))
        {
            resolved.entry(key.clone()).or_default().insert(category);
        }
    }
}

pub(super) fn fill_ordering(
    target: &mut SnapshotTable,
    relation: &SchemaRelation,
    observed: &SnapshotTable,
    schema: Option<&str>,
) -> Option<std::collections::BTreeSet<String>> {
    let mut sourced = None;
    for category in [Category::Columns, Category::Indexes] {
        if !relation.coverage.category(category).is_proven()
            && (category != Category::Columns || observed.columns.is_some())
        {
            fill(target, observed, category);
            if category == Category::Columns {
                union_replay_columns(target, relation, schema);
                let replayed: std::collections::BTreeSet<&str> = relation
                    .columns_known_to_replay()
                    .map(|(_, column)| column.name.as_str())
                    .collect();
                sourced = target.columns.as_ref().map(|columns| {
                    columns
                        .keys()
                        .filter(|name| !replayed.contains(name.as_str()))
                        .cloned()
                        .collect()
                });
            }
        }
    }
    sourced
}

// Ordering rows prove column presence and type at snapshot time but never
// carry comments or enum definitions. Replay records may be stale after an
// opaque mutation invalidated the table's coverage, so the observed row wins
// for overlapping columns then; otherwise replay's statically proven type is
// final and a contradicting snapshot row predates the migration. Columns only
// replay knows about are unioned in.
pub(super) fn union_replay_columns(
    target: &mut SnapshotTable,
    relation: &SchemaRelation,
    schema: Option<&str>,
) {
    let Some(columns) = target.columns.as_mut() else {
        return;
    };
    let replay_types_final = !relation.coverage.columns.is_mutation_unknown();
    for (index, column) in relation.columns_known_to_replay() {
        if let Some(row) = columns.get_mut(&column.name) {
            row.comment.clone_from(&column.comment);
            if replay_types_final {
                row.data_type =
                    crate::catalog::from_state::convert_column(column, 0, schema).data_type;
            }
        } else {
            columns.insert(
                column.name.clone(),
                crate::catalog::from_state::convert_column(column, (index + 1) as u32, schema),
            );
        }
    }
}

#[cfg(test)]
mod tests;
