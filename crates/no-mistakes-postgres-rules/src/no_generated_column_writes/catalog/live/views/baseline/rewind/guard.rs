use super::{relation_part_key, relation_suffix_key, unique_suffix_match, BTreeMap, BTreeSet};
pub(super) fn insert_guarded_source(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    source: &str,
    bare: &str,
    maybe_non_view: bool,
) {
    if !maybe_non_view {
        views.insert(source.to_owned());
        return;
    }
    views.insert(bare.to_owned());
    if bare != source {
        let schema = &source[..source.len() - bare.len() - 1];
        ordered_views
            .entry(bare.to_owned())
            .or_default()
            .push(schema.to_owned());
    }
}

pub(super) fn downgrade_snapshot_view(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    view: &no_mistakes_postgres_sql::schema_state::SqlSchemaCreateView,
    key: &str,
) {
    let bare = relation_part_key(&view.name.name);
    let existing = if views.contains(key) {
        Some(key.to_owned())
    } else if relation_suffix_key(key) == key {
        unique_suffix_match(views, key)
    } else {
        None
    };
    if let Some(found) = existing {
        views.remove(&found);
        views.insert(bare.clone());
        if let Some(schema) = found.strip_suffix(&format!(".{bare}")) {
            let entry = ordered_views.entry(bare).or_default();
            if !entry.iter().any(|s| s == schema) {
                entry.push(schema.to_owned());
            }
        }
    }
}
