use super::Policy;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::{SqlPossibleTemporary, SqlQueryShape};

/// Whether an enabled shape would look a table of `file` up in `catalog` and not find it.
pub fn needs_table_facts<A>(
    file: &SqlStatementFileFacts,
    opts: &Policy<A>,
    catalog: &SchemaCatalog,
    default_schema: &str,
) -> bool {
    let shapes = &opts.shapes;
    let unknown = |table: &str| crate::relations::unknown_user_table(catalog, table);
    // A temporary table hides the lasting one unless a schema is searched before it.
    let reads_lasting = |temp: &Option<SqlPossibleTemporary>| {
        temp.as_ref()
            .is_none_or(|temp| !temp.uncertain_lifetime && !temp.earlier_schemas.is_empty())
    };
    let count = shapes.count_boolean_expression
        && file.query_shapes.iter().any(|fact| {
            matches!(&fact.shape, SqlQueryShape::CountColumn { table, possible_temporary, .. }
                if reads_lasting(possible_temporary) && unknown(table))
        });
    let sweep = shapes.updated_at_sweep
        && file.range_sweeps.iter().any(|sweep| {
            opts.iteration.updated_at_columns.iter().any(|column| {
                sweep.opaque_columns.contains(column)
                    || sweep.range_columns.contains(column)
                    || sweep.order_columns.contains(column)
                    || sweep.unqualified_columns.contains(column)
                    || sweep
                        .schema_qualified_columns
                        .iter()
                        .any(|(_, name)| name == column)
            }) && !sweep.has_column_aliases
                && unknown(&sweep.table)
        });
    let predicates = file
        .selects
        .iter()
        .flat_map(|select| &select.catalog_predicates)
        .any(|predicate| {
            ((shapes.disjoint_target_or && !predicate.equal_parameter_columns.is_empty())
                || (shapes.vacuous_not_null_or && !predicate.vacuous_columns.is_empty()))
                && unknown(&predicate.table)
        });
    let upsert = shapes.upsert_overwrites_all
        && file.inserts.iter().any(|insert| {
            super::catalog::may_overwrite_all(insert)
                && !opts.upsert_overwrite_reasons.iter().any(|(table, reason)| {
                    !reason.trim().is_empty()
                        && crate::relations::names_relation(
                            table,
                            &insert.catalog_table,
                            default_schema,
                        )
                })
                && unknown(&insert.catalog_table)
        });
    count || sweep || predicates || upsert
}
