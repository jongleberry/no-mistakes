use super::super::{columns::equivalent_type, table::Comparison};
use crate::catalog::{from_state::format_data_type, snapshot::SnapshotTable};
use no_mistakes_postgres_sql::SchemaRelation;

pub(in crate::catalog::supplement) fn merge_table(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    observed_schema: Option<&str>,
    context: &mut Comparison<'_>,
) {
    let column_type = |name: &str| {
        let observed = candidate.columns.as_ref()?.get(name)?;
        matching_column_type(relation, name, &observed.data_type, observed_schema)
    };
    super::merge(
        relation,
        &mut baseline.indexes,
        &candidate.indexes,
        column_type,
        context,
    );
}

pub(in crate::catalog::supplement) fn matching_column_type<'a>(
    relation: &SchemaRelation,
    name: &str,
    observed_type: &'a str,
    observed_schema: Option<&str>,
) -> Option<&'a str> {
    if !relation.coverage.columns.is_proven() {
        return None;
    }
    let migration = relation.columns.iter().find(|column| column.name == name)?;
    if migration.type_uncertainty.is_some() {
        return None;
    }
    // Replay retains the declared spelling and resolved enum identity.
    // Project that identity into the catalog's type namespace before comparing.
    let replayed_type = format_data_type(
        &migration.data_type,
        migration.enum_type.as_ref(),
        observed_schema,
    );
    equivalent_type(&replayed_type, observed_type).then_some(observed_type)
}
