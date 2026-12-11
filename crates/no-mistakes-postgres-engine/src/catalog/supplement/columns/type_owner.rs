use crate::catalog::names::decoded_parts;
use crate::catalog::snapshot::SnapshotColumn;
use no_mistakes_postgres_sql::SchemaColumn;

#[cfg(test)]
mod tests;

pub(super) fn reconcile(
    column: &SchemaColumn,
    replayed: &mut SnapshotColumn,
    observed: &SnapshotColumn,
) -> bool {
    if !replayed.uncertain_type_owner {
        return false;
    }
    let authored = column.data_type.trim_end_matches("[]");
    let actual = observed.data_type.trim_end_matches("[]");
    if column.data_type[authored.len()..] != observed.data_type[actual.len()..] {
        return false;
    }
    let authored = decoded_parts(authored);
    match decoded_parts(actual).as_slice() {
        [name] => authored == [name.as_str()],
        [owner, name]
            if authored == [name.as_str()]
                && column
                    .possible_type_schemas
                    .iter()
                    .any(|candidate| candidate == owner || candidate == "$user") =>
        {
            replayed.data_type.clone_from(&observed.data_type);
            replayed.uncertain_type_owner = false;
            true
        }
        _ => false,
    }
}
