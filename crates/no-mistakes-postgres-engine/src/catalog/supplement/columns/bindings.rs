use super::types::{compare_unresolved_type, TypeComparison};
use crate::catalog::{enum_types::type_spelling_is_builtin, snapshot::SnapshotColumn};
use no_mistakes_postgres_sql::{
    decoded_parts, idents::pg_quote_ident, schema_state::PossibleTypeSchemas, SchemaColumn,
};
use std::collections::BTreeMap;

/// A single lookup cannot bind the same unqualified element name to two schemas.
/// Keep every participant unresolved on the SQL side rather than choosing the
/// first catalog column as the authority.
pub(super) fn contradictions<'a>(
    columns: &'a [SchemaColumn],
    supplied: &BTreeMap<String, SnapshotColumn>,
    schema: Option<&str>,
) -> BTreeMap<&'a str, String> {
    let mut groups = BTreeMap::new();
    for column in columns {
        if let Some((step, name, owner)) = observation(column, supplied, schema) {
            groups
                .entry((step, name))
                .or_insert_with(Vec::new)
                .push((column, owner));
        }
    }

    let mut conflicts = BTreeMap::new();
    for ((_, name), observations) in groups {
        if !observations.windows(2).any(|pair| pair[0].1 != pair[1].1) {
            continue;
        }
        for (column, owner) in observations {
            let suffix = if column.data_type.ends_with("[]") {
                "[]"
            } else {
                ""
            };
            let qualified = format!(
                "{}.{}{suffix}",
                pg_quote_ident(&owner),
                pg_quote_ident(&name)
            );
            conflicts.insert(column.name.as_str(), qualified);
        }
    }
    conflicts
}

fn observation(
    column: &SchemaColumn,
    supplied: &BTreeMap<String, SnapshotColumn>,
    schema: Option<&str>,
) -> Option<(usize, String, String)> {
    let uncertainty = column.type_uncertainty.as_ref()?;
    let PossibleTypeSchemas::Unresolved(path) = &uncertainty.possible_schemas else {
        return None;
    };
    let step = uncertainty.origin.replay_step()?;
    let authored = &column.data_type;
    let [name] = <[String; 1]>::try_from(decoded_parts(authored.trim_end_matches("[]"))).ok()?;
    let actual = &supplied.get(&column.name)?.data_type;
    let owner = observed_owner(&name, actual, schema)?;
    // A type already excluded by the search path cannot implicate its siblings.
    (compare_unresolved_type(authored, actual, path.as_deref(), schema)
        != TypeComparison::Different)
        .then_some((step, name, owner))
}

fn observed_owner(name: &str, actual: &str, schema: Option<&str>) -> Option<String> {
    let base = actual.trim_end_matches("[]");
    match decoded_parts(base).as_slice() {
        [owner, observed] if observed == name => Some(owner.clone()),
        [observed] if observed == name && !type_spelling_is_builtin(base) => {
            schema.map(str::to_owned)
        }
        _ => None,
    }
}
