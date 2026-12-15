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
    let column_type = |name: &str, index: &no_mistakes_postgres_sql::SchemaIndex| {
        let observed = candidate.columns.as_ref()?.get(name)?;
        let projected = baseline.columns.as_ref()?.get(name)?;
        matching_column_type(
            relation,
            name,
            &observed.data_type,
            observed_schema,
            projected.type_uncertainty.is_none(),
            candidate.visible_varchar_comparison,
            index.operator_schema.as_deref(),
        )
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
    reconciled: bool,
    visible_varchar_comparison: bool,
    operator_schema: Option<&str>,
) -> Option<(&'a str, bool)> {
    if !relation.coverage.columns.is_proven() {
        return None;
    }
    if visible_varchar_comparison
        && super::super::constraints::is_varchar_type(observed_type)
        && operator_schema != Some(observed_schema?)
    {
        return None;
    }
    let migration = relation.columns.iter().find(|column| column.name == name)?;
    if migration.type_uncertainty.is_some() && !reconciled {
        return None;
    }
    // Replay retains the declared spelling and resolved enum identity.
    // Project that identity into the catalog's type namespace before comparing.
    let replayed_type = format_data_type(
        &migration.data_type,
        migration.enum_type.as_ref(),
        observed_schema,
    );
    if equivalent_type(&replayed_type, observed_type) {
        return Some((observed_type, visible_varchar_comparison));
    }
    // Unscoped replay qualifies local enum columns, but the predicate still
    // uses the catalog's search path. Only undo that exact qualification.
    let (owner, _) = migration.enum_type.as_ref()?;
    if owner != observed_schema? {
        return None;
    }
    let schema = no_mistakes_postgres_sql::idents::pg_quote_ident(owner);
    observed_type
        .strip_prefix(&format!("{schema}."))
        .filter(|bare| *bare == replayed_type)
        .map(|bare| (bare, visible_varchar_comparison))
}
