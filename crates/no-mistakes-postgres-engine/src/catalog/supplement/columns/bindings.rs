use super::types::{compare_unresolved_type, TypeComparison};
use crate::catalog::enum_types::type_spelling_is_builtin;
use no_mistakes_postgres_sql::{
    decoded_parts, idents::pg_quote_ident, schema_state::PossibleTypeSchemas, SchemaColumn,
};
use std::collections::{BTreeMap, BTreeSet};

/// A single lookup cannot bind the same unqualified element name to two schemas.
/// Keep every participant unresolved on the SQL side rather than choosing the
/// first catalog column as the authority.
pub(in crate::catalog::supplement) fn contradictions<'a, 'b>(
    columns: &'a [SchemaColumn],
    supplied: impl Fn(&str) -> Option<&'b str>,
    schema: Option<&str>,
) -> BTreeMap<&'a str, String> {
    let witnessed: BTreeSet<_> = columns
        .iter()
        .filter_map(|column| Some((column.statement_step?, catalog_array(column)?)))
        .collect();
    let mut conflicts = BTreeMap::new();
    let mut groups = BTreeMap::new();
    for column in columns {
        if let Some((step, name, owner, qualified)) =
            observation(column, supplied(&column.name), schema)
        {
            let key = (step, name);
            if witnessed.contains(&key) && excluded_by_catalog(column, &key.1, &owner) {
                conflicts.insert(column.name.as_str(), qualified);
                continue;
            }
            groups
                .entry(key)
                .or_insert_with(Vec::new)
                .push((column, owner, qualified));
        }
    }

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
    supplied: Option<&str>,
    schema: Option<&str>,
) -> Option<(usize, String, String, String)> {
    let uncertainty = column.type_uncertainty.as_ref()?;
    let step = column.statement_step?;
    let authored = &column.data_type;
    let [name] = <[String; 1]>::try_from(decoded_parts(authored.trim_end_matches("[]"))).ok()?;
    let actual = supplied?;
    let base = actual.trim_end_matches("[]");
    let parts = decoded_parts(base);
    let (owner, qualified) = match parts.as_slice() {
        [owner, _] => (owner.clone(), actual.to_owned()),
        [_] if type_spelling_is_builtin(base) => {
            let value = if actual == authored {
                format!("pg_catalog.{actual}")
            } else {
                actual.to_owned()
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
        PossibleTypeSchemas::UnknownKey => false,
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

// Explicit SQL references establish array availability even when a snapshot
// carries no server version. An observed catalog value alone cannot prove it.
fn catalog_array(column: &SchemaColumn) -> Option<String> {
    let ty = &column.data_type;
    let base = ty.trim_end_matches("[]");
    let parts = decoded_parts(base);
    let [schema, name] = parts.as_slice() else {
        return None;
    };
    if schema != "pg_catalog" {
        return None;
    }
    let array = if name.starts_with('_') {
        name.clone()
    } else if base != ty
        || matches!(name.as_str(), "xid8" | "pg_snapshot" | "regcollation")
        || name.ends_with("multirange")
    {
        format!("_{name}")
    } else {
        return None;
    };
    no_mistakes_postgres_sql::schema_state::is_catalog_builtin_type_name(&array).then_some(array)
}

fn excluded_by_catalog(column: &SchemaColumn, name: &str, owner: &str) -> bool {
    matches!(column.type_uncertainty.as_ref().map(|u| &u.possible_schemas),
        Some(PossibleTypeSchemas::Unresolved(path))
            if super::types::scope::visible(path.as_deref(), name, owner, true) == Some(false))
}
