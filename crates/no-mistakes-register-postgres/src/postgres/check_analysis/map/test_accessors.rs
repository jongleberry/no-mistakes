use super::{Arc, BTreeMap, CheckFactMap, PostgresMapFacts, PreparedPostgresFacts, SchemaCatalog};
use crate::CheckFactMapPostgresExt as _;

pub(in super::super) fn postgres_mut(facts: &mut CheckFactMap) -> &mut PreparedPostgresFacts {
    &mut postgres_map_mut(facts).prepared
}

pub(in super::super) fn postgres_catalogs_mut(
    facts: &mut CheckFactMap,
) -> &mut BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>> {
    &mut postgres_map_mut(facts).catalogs
}

fn postgres_map_mut(facts: &mut CheckFactMap) -> &mut PostgresMapFacts {
    let needs_owned = facts
        .postgres_payload
        .as_ref()
        .is_none_or(|payload| Arc::strong_count(payload) != 1);
    if needs_owned {
        facts.postgres_payload = Some(Arc::new(facts.postgres_map().clone()));
    }
    Arc::get_mut(facts.postgres_payload.as_mut().unwrap())
        .unwrap()
        .downcast_mut()
        .expect("Postgres request fact payload")
}
