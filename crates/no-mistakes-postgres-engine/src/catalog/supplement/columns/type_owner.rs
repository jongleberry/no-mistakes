use crate::catalog::column::possible_owner;
use crate::catalog::from_state::format_scoped_reference;
use crate::catalog::names::decoded_parts;
use crate::catalog::snapshot::SnapshotColumn;
use no_mistakes_postgres_sql::{schema_state::is_catalog_builtin_type_name, SchemaColumn};

#[cfg(test)]
mod tests;

pub(super) fn reconcile(
    column: &SchemaColumn,
    replayed: &mut SnapshotColumn,
    observed: &SnapshotColumn,
    (observed_schema, output_schema): (Option<&str>, Option<&str>),
) -> bool {
    let Some(schemas) = column
        .type_uncertainty
        .as_ref()
        .and_then(|uncertainty| uncertainty.possible_schemas.shadowed_enum())
    else {
        return false;
    };
    let authored = column.data_type.trim_end_matches("[]");
    let actual = observed.data_type.trim_end_matches("[]");
    if column.data_type[authored.len()..] != observed.data_type[actual.len()..] {
        return false;
    }
    let parts = decoded_parts(actual);
    let (owner, name) = match parts.as_slice() {
        [name] => (
            observed_schema.filter(|_| !is_catalog_builtin_type_name(actual)),
            name,
        ),
        [owner, name] => (Some(owner.as_str()), name),
        _ => return false,
    };
    if decoded_parts(authored) != [name.as_str()] {
        return false;
    }
    let Some(owner) = owner else {
        return true;
    };
    if !possible_owner(schemas, owner) {
        return false;
    }
    let suffix = &observed.data_type[actual.len()..];
    replayed.data_type = format!(
        "{}{suffix}",
        format_scoped_reference(owner, name, output_schema)
    );
    replayed.type_uncertainty = None;
    true
}
