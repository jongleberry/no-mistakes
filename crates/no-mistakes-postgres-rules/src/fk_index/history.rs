//! Whether a foreign key still lacks an index once every selected migration has run.
use super::{covers as covers_declared, indexes_by_table};
use crate::migration_history::{
    diagnosed, names_table, same_migration, same_name, Fate, HistoryCache, HistoryGap,
    MigrationHistory, Recorded, Statement,
};
use no_mistakes_postgres_sql::migration::predicate::not_null_predicate_column;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaIndex, SchemaProvenance, SchemaRelation, SqlForeignKeyMetadata,
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub(super) enum IndexVerdict {
    /// A later migration dropped the table, the column or the foreign key.
    Removed,
    Covered,
    /// No index: the provenance names the statement that dropped the last one, and `None`
    /// means that no migration declares one.
    Missing(Option<SchemaProvenance>),
    /// The migrations declare an index, and the replay does not prove that it is gone.
    Undecided(Option<HistoryGap>),
}

pub(super) struct Decision<'a> {
    pub(super) file: String,
    pub(super) facts: &'a SqlSchemaFileFacts,
    pub(super) fk: &'a SqlForeignKeyMetadata,
    pub(super) verdict: IndexVerdict,
}

pub(super) fn decide<'a>(
    root: &Path,
    files: &[&'a SqlSchemaFileFacts],
    cache: &HistoryCache,
) -> Vec<Decision<'a>> {
    if files.iter().all(|file| file.foreign_keys.is_empty()) {
        return Vec::new();
    }
    let history = cache.replay(root, files);
    let diagnosed = diagnosed(root, files);
    let declared = indexes_by_table(files);
    let mut decisions = Vec::new();
    for &facts in files {
        let file = relative_slash_path(root, &facts.path);
        for fk in &facts.foreign_keys {
            if history.skipped_addition(&file, fk) {
                continue;
            }
            let Some(column) = fk.column_names.first() else {
                continue;
            };
            let has_declared_index = declared.get(&fk.table_name).is_some_and(|indexes| {
                // Only replay can establish that a conditional column was added.
                indexes
                    .iter()
                    .any(|index| !index.conditional_column && covers_declared(index, column))
            });
            let verdict = match live(&history, &file, facts, fk) {
                Fate::Live(relation, key) => judge(&history, relation, &key),
                Fate::Removed => IndexVerdict::Removed,
                Fate::Unknown => IndexVerdict::Undecided(None),
            };
            decisions.push(Decision {
                file: file.clone(),
                facts,
                fk,
                verdict: match verdict {
                    IndexVerdict::Undecided(_) if !has_declared_index => {
                        IndexVerdict::Missing(None)
                    }
                    IndexVerdict::Undecided(gap) => IndexVerdict::Undecided(
                        gap.filter(|gap| !diagnosed.contains(&(gap.file.clone(), gap.line))),
                    ),
                    proven => proven,
                },
            });
        }
    }
    decisions
}

fn live<'a>(
    history: &'a MigrationHistory,
    file: &str,
    facts: &SqlSchemaFileFacts,
    fk: &SqlForeignKeyMetadata,
) -> Fate<'a> {
    let is = |written: &SqlForeignKeyMetadata, key: &Recorded<'_>| {
        names_table(&written.table_name, key.table.0, key.table.1)
            && key.columns.len() == written.column_names.len()
            && written
                .column_names
                .iter()
                .zip(key.columns)
                .all(|(a, b)| same_name(a, b))
    };
    let siblings = || {
        facts.foreign_keys.iter().filter(|other| {
            other.replay_line == fk.replay_line && !history.skipped_addition(file, other)
        })
    };
    history.fate(
        &Statement::of_keys(file, fk.replay_line, siblings().count()),
        |key| is(fk, key),
        |key| siblings().any(|written| is(written, key)),
    )
}

/// Judges one live key by the indexes that are left on its table.
fn judge(history: &MigrationHistory, relation: &SchemaRelation, fk: &Recorded<'_>) -> IndexVerdict {
    let Some(column) = fk.columns.first() else {
        return IndexVerdict::Undecided(None);
    };
    let undecided = |at: Option<(&str, usize)>| {
        IndexVerdict::Undecided(at.map(|(file, line)| HistoryGap {
            file: file.to_owned(),
            line,
            object: format!("{}.{column}", relation.name),
        }))
    };
    let place = |doubt: Option<&OpaqueSchemaStatement>| {
        undecided(doubt.map(|it| (it.file.as_str(), it.line)))
    };
    let mut covering = relation
        .indexes
        .values()
        .filter(|index| covers(index, column))
        .peekable();
    if covering.peek().is_none() {
        let dropped = || {
            relation
                .removed_indexes
                .iter()
                .filter(|(index, _)| covers(index, column))
        };
        let doubtful = dropped().any(|(index, at)| {
            same_migration(&fk.declared.file, &at.file)
                || history.is_rollback(&index.provenance, at, fk.table, &index.name)
        });
        let back = dropped().find_map(|(index, at)| history.may_be_back(index, at));
        if back.is_some() {
            return undecided(back);
        }
        // Without a drop on record, the replay may never have applied the index.
        return match dropped().next_back() {
            // A statement that only drops indexes cannot bring one back.
            Some((_, at)) if !doubtful => history
                .index_doubts(relation)
                .into_iter()
                .find(|doubt| !doubt.is_some_and(|it| history.only_drops(it)))
                .map_or_else(|| IndexVerdict::Missing(Some(at.clone())), place),
            _ => IndexVerdict::Undecided(None),
        };
    }
    // One index that no uncertain statement can have dropped is enough.
    let doubts: Option<Vec<_>> = covering
        .map(|index| {
            history
                .index_doubts(relation)
                .into_iter()
                .find(|doubt| !doubt.is_some_and(|it| history.keeps(it, index)))
                .map(place)
                .or_else(|| {
                    let drop = history.dropped_since(relation, index)?;
                    Some(undecided(Some(drop)))
                })
        })
        .collect();
    doubts
        .and_then(|doubts| doubts.into_iter().next())
        .unwrap_or(IndexVerdict::Covered)
}

fn covers(index: &SchemaIndex, column: &str) -> bool {
    let leads = index
        .keys
        .first()
        .is_some_and(|key| key.column.as_deref() == Some(column));
    let whole = index.predicate.is_none()
        || index
            .ast
            .as_ref()
            .and_then(|ast| ast.predicate.as_ref())
            .and_then(not_null_predicate_column)
            .is_some_and(|name| same_name(&name, column));
    leads && whole && matches!(index.access_method.as_str(), "btree" | "hash")
}
