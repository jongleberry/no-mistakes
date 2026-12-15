use super::{
    relation_part_key, CatalogTable, PendingDdl, SchemaCatalog, SearchPathResolution, BOOLEAN,
    UNCERTAIN,
};
use no_mistakes_postgres_sql::statement_facts::SqlRelationPresence as Presence;

pub(super) fn default_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    path: &[String],
    pending: &PendingDdl,
) -> Option<(&'a CatalogTable, &'static str)> {
    for schema in path {
        let name = format!("{}.{table}", relation_part_key(schema));
        if pending.presence.get(&name) == Some(&Presence::Absent) {
            continue;
        }
        if let Some(input) = catalog.bounded_relation(&name) {
            return Some((input, BOOLEAN));
        }
        // A known relation outside the selected catalog still stops lookup.
        match pending.presence.get(&name) {
            Some(Presence::Present) => return None,
            Some(Presence::Possible) => break,
            Some(Presence::IfPresent(source)) => {
                match catalog.resolve_before_temp(std::slice::from_ref(schema), source) {
                    SearchPathResolution::Physical(_) => return None,
                    SearchPathResolution::Unknown => break,
                    SearchPathResolution::Temporary => {}
                }
            }
            _ => {}
        }
        if catalog.has_exact_relation(&name) {
            return None;
        }
        match catalog.resolve_before_temp(std::slice::from_ref(schema), table) {
            SearchPathResolution::Temporary => continue,
            SearchPathResolution::Physical(_) => return None,
            SearchPathResolution::Unknown => break,
        }
    }
    let fallback = catalog.bounded_relation(table)?;
    if catalog.declared_schema().is_some_and(|owner| {
        pending
            .presence
            .get(&format!("{}.{table}", relation_part_key(owner)))
            == Some(&Presence::Absent)
    }) {
        return None;
    }
    Some((fallback, UNCERTAIN))
}
