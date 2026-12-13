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
        if let Some((step, name, owner, qualified)) = observation(column, supplied, schema) {
            groups
                .entry((step, name))
                .or_insert_with(Vec::new)
                .push((column, owner, qualified));
        }
    }

    let mut conflicts = BTreeMap::new();
    for observations in groups.into_values() {
        if !observations.windows(2).any(|pair| pair[0].1 != pair[1].1) {
            continue;
        }
        for (column, _, qualified) in observations {
            conflicts.insert(column.name.as_str(), qualified);
        }
    }
    conflicts
}

fn observation(
    column: &SchemaColumn,
    supplied: &BTreeMap<String, SnapshotColumn>,
    schema: Option<&str>,
) -> Option<(usize, String, String, String)> {
    let uncertainty = column.type_uncertainty.as_ref()?;
    let step = uncertainty.statement_step?;
    let authored = &column.data_type;
    let [name] = <[String; 1]>::try_from(decoded_parts(authored.trim_end_matches("[]"))).ok()?;
    let actual = &supplied.get(&column.name)?.data_type;
    let base = actual.trim_end_matches("[]");
    let parts = decoded_parts(base);
    let (owner, qualified) = match parts.as_slice() {
        [owner, _] => (owner.clone(), actual.clone()),
        [_] if type_spelling_is_builtin(base) => {
            let value = if actual == authored {
                format!("pg_catalog.{actual}")
            } else {
                actual.clone()
            };
            ("pg_catalog".to_owned(), value)
        }
        [_] => {
            let owner = schema?;
            (
                owner.to_owned(),
                format!("{}.{actual}", pg_quote_ident(owner)),
            )
        }
        _ => return None,
    };
    // A type already excluded by the search path cannot implicate its siblings.
    let possible = match &uncertainty.possible_schemas {
        PossibleTypeSchemas::Unresolved(path) => {
            compare_unresolved_type(authored, actual, path.as_deref(), schema)
                != TypeComparison::Different
        }
        PossibleTypeSchemas::ShadowedEnum(schemas) => {
            parts.last() == Some(&name)
                && authored.ends_with("[]") == actual.ends_with("[]")
                && crate::catalog::column::possible_owner(schemas, &owner)
        }
    };
    possible.then_some((step, name, owner, qualified))
}
