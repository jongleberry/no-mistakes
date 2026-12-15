use no_mistakes_postgres_engine::generated_replay as replay;
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeSet;

pub(in super::super) fn identities(
    relation: &str,
    schema: &str,
    scope: Option<&SqlCreationNamespace>,
    namespace: Option<&str>,
    names: &BTreeSet<String>,
    guarded: bool,
) -> Option<(String, String)> {
    let destination = replay::move_destination(relation, schema);
    let mut source = replay::move_target(scope, namespace, relation, guarded, |key| {
        names.contains(key)
    })?
    .into_owned();
    // Without a declared namespace, the role schema can precede public.
    // Keep an unknown ambient source bare for qualified pending writes.
    if guarded
        && namespace.is_none()
        && relation_suffix_key(relation) == relation
        && matches!(scope, None | Some(SqlCreationNamespace::Ambient))
        && !names.contains(&source)
    {
        return Some((relation.to_owned(), destination));
    }
    if source == relation && relation_suffix_key(relation) == relation && !names.contains(relation)
    {
        source = format!("{}.{relation}", namespace?);
    }
    Some((source, destination))
}
