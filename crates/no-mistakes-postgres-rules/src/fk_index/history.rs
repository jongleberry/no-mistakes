//! Whether a foreign key still lacks an index once every selected migration has run.
use super::{covers as covers_declared, indexes_by_table};
use crate::migration_history::{
    declared_at, diagnosed, same_migration, same_name, Fate, HistoryCache, HistoryGap,
    MigrationHistory,
};
use no_mistakes_postgres_sql::migration::predicate::not_null_predicate_column;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaForeignKey, SchemaIndex, SchemaProvenance, SchemaRelation,
    SqlForeignKeyMetadata, SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) enum IndexVerdict {
    /// The table, the column or the foreign key is gone.
    Removed,
    Covered,
    /// No index is left; the provenance names the statement that dropped the last one.
    Missing(Option<SchemaProvenance>),
    /// The migrations declare an index, but the replay cannot prove that it is left.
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
            let Some(column) = fk.column_names.first() else {
                continue;
            };
            let has_declared_index = declared
                .get(&fk.table_name)
                .is_some_and(|indexes| indexes.iter().any(|index| covers_declared(index, column)));
            let verdict = match live(&history, &file, facts, fk) {
                Fate::Live(key) => judge(&history, key),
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

type LiveKey<'a> = (&'a SchemaRelation, &'a SchemaForeignKey);

fn live<'a>(
    history: &'a MigrationHistory,
    file: &str,
    facts: &SqlSchemaFileFacts,
    fk: &SqlForeignKeyMetadata,
) -> Fate<LiveKey<'a>> {
    let line = BTreeSet::from([fk.replay_line]);
    let candidates: Vec<LiveKey<'_>> = history
        .relations()
        .flat_map(|relation| {
            relation
                .foreign_keys
                .values()
                .map(move |key| (relation, key))
        })
        .filter(|(_, key)| key.partition_of.is_none() && declared_at(&key.provenance, file, &line))
        .collect();
    let is = |written: &SqlForeignKeyMetadata, (relation, key): &LiveKey<'_>| {
        same_name(&written.table_name, &relation.name)
            && key.columns.len() == written.column_names.len()
            && written
                .column_names
                .iter()
                .zip(&key.columns)
                .all(|(a, b)| same_name(a, b))
    };
    let find = |written: &SqlForeignKeyMetadata| candidates.iter().find(|key| is(written, key));
    if let Some(found) = find(fk) {
        return Fate::Live(*found);
    }
    // One statement can declare several keys. A later rename is certain only when a single key
    // of that line and a single declaration are left over.
    let siblings = || {
        facts
            .foreign_keys
            .iter()
            .filter(|other| other.replay_line == fk.replay_line)
    };
    let left: Vec<_> = candidates
        .iter()
        .filter(|key| !siblings().any(|written| is(written, key)))
        .collect();
    match left.as_slice() {
        [] => history.fate_of_missing(&fk.table_name, file, fk.replay_line),
        [renamed] if siblings().filter(|written| find(written).is_none()).count() == 1 => {
            Fate::Live(**renamed)
        }
        _ => Fate::Unknown,
    }
}

/// Judges one live key by the indexes that are left on its table.
fn judge(history: &MigrationHistory, (relation, fk): LiveKey<'_>) -> IndexVerdict {
    let Some(column) = fk.columns.first() else {
        return IndexVerdict::Undecided(None);
    };
    let undecided = |statement: Option<&OpaqueSchemaStatement>| {
        IndexVerdict::Undecided(statement.map(|statement| HistoryGap {
            file: statement.file.clone(),
            line: statement.line,
            object: format!("{}.{column}", relation.name),
        }))
    };
    let mut covering = relation
        .indexes
        .values()
        .filter(|index| covers(index, column))
        .peekable();
    if covering.peek().is_none() {
        if let Some(statement) = history.index_doubts(relation).first() {
            return undecided(*statement);
        }
        let mut dropped = relation.removed_indexes.iter().rev();
        return match dropped.find(|(index, _)| covers(index, column)) {
            // The drop may be the rollback of the migration that creates the index.
            Some((index, at)) if same_migration(&index.provenance.file, &at.file) => {
                IndexVerdict::Undecided(None)
            }
            Some((_, at)) => IndexVerdict::Missing(Some(at.clone())),
            None if history.created_twice(relation) => IndexVerdict::Undecided(None),
            None => IndexVerdict::Missing(None),
        };
    }
    // One index that no uncertain statement can have dropped is enough.
    let doubts: Option<Vec<_>> = covering
        .map(|index| {
            history
                .index_doubts(relation)
                .into_iter()
                .find(|doubt| !doubt.is_some_and(|at| history.drops_other(at, &index.name)))
        })
        .collect();
    match doubts {
        Some(doubts) => undecided(doubts[0]),
        None => IndexVerdict::Covered,
    }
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
