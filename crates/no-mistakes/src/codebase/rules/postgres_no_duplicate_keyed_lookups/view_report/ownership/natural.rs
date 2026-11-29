use super::{relation_owns_column, SchemaCatalog, SqlViewUseFact};

pub(super) fn uses_other_columns(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
) -> Option<bool> {
    if usage.natural_join_peers.is_empty() {
        return Some(false);
    }
    let layout = catalog.and_then(|catalog| catalog.view_column_layout(&usage.relation));
    let mut uncertain = false;
    for group in &usage.natural_join_peers {
        let Some(layout) = layout.as_deref() else {
            uncertain |= group.opaque
                || !group.relations.is_empty()
                || group.known_columns.iter().any(|name| name != "id");
            continue;
        };
        for (index, name) in layout.iter().enumerate() {
            let name = usage.column_aliases.get(index).unwrap_or(name);
            if name == "id" {
                continue;
            }
            if group.known_columns.contains(name) {
                return Some(true);
            }
            uncertain |= group.opaque;
            for relation in &group.relations {
                match catalog.and_then(|catalog| relation_owns_column(catalog, relation, name)) {
                    Some(true) => return Some(true),
                    None => uncertain = true,
                    Some(false) => {}
                }
            }
        }
    }
    (!uncertain).then_some(false)
}
