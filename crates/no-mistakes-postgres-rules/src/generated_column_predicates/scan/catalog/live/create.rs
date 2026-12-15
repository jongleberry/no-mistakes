use super::{column_map, replay, LiveEntry};
use no_mistakes_postgres_engine::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::schema_state::SqlQualifiedName;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeMap;

pub(super) fn apply(
    tables: &mut BTreeMap<String, LiveEntry>,
    event: &SqlTableSchemaEvent,
    file: &super::SqlSchemaFileFacts,
) -> Option<String> {
    let SqlTableSchemaEvent::Create {
        table,
        relation_key,
        temporary,
        on_commit_drop,
        creation_namespace,
        if_not_exists,
        columns,
        ..
    } = event
    else {
        return None;
    };
    let creation = replay::creation(
        tables,
        relation_key,
        &replay::creation_namespace(file, event, creation_namespace),
        None,
        *temporary,
        *on_commit_drop,
        *if_not_exists,
    );
    if !matches!(creation.guard, replay::Guard::Apply | replay::Guard::Peer) {
        return None;
    }
    let key = creation.target;
    tables.insert(
        key.clone(),
        LiveEntry {
            display: table.clone(),
            columns: column_map(columns),
            identity: creation.identity,
        },
    );
    Some(key)
}

pub(super) fn apply_rename(
    tables: &mut BTreeMap<String, LiveEntry>,
    scope: Option<&SqlCreationNamespace>,
    table: &SqlQualifiedName,
    new: &str,
) -> Option<(String, String)> {
    let bare = relation_part_key(&table.name);
    let relation_key = match &table.schema {
        Some(schema) => format!("{}.{bare}", relation_part_key(schema)),
        None => bare,
    };
    let resolved = replay::mutation_key(tables, scope, None, &relation_key)?;
    let src = replay::alter_key(tables, &resolved, false)?;
    let mut entry = tables.remove(&src)?;
    let src_bare = relation_suffix_key(&src);
    let new_bare = relation_part_key(new);
    let dst = format!("{}{new_bare}", &src[..src.len() - src_bare.len()]);
    entry.display = dst.clone();
    tables.insert(dst.clone(), entry);
    Some((src, dst))
}
