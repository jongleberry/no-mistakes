use super::{
    relation_part_key, relation_suffix_key, LiveTables, SqlCreationNamespace, SqlQualifiedName,
};
pub(in super::super) fn existing_view_key(
    tables: &LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    name: &SqlQualifiedName,
) -> Option<String> {
    let bare = relation_part_key(&name.name);
    let effective = scope.unwrap_or(&SqlCreationNamespace::Ambient);
    if let Some(key) = SqlCreationNamespace::mutation_key(
        Some(effective),
        &bare,
        tables.namespace.as_deref(),
        |candidate| tables.occupied_views.contains(candidate),
    ) {
        if tables.occupied_views.contains(key.as_ref()) {
            return Some(key.into_owned());
        }
    }
    if !matches!(effective, SqlCreationNamespace::Ambient) || tables.namespace.is_some() {
        return None;
    }
    let mut matches = tables.occupied_views.iter().filter(|existing| {
        !existing.starts_with("pg_temp.") && relation_suffix_key(existing) == bare
    });
    match (matches.next(), matches.next()) {
        (Some(found), None) => Some(found.clone()),
        _ => None,
    }
}
