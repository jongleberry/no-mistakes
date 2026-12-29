pub(super) mod bindings;
mod comments;
mod defaults;
mod generated;
mod type_owner;
mod types;
pub(super) use types::{equivalent_type, reconcile_type, TypeComparison};

use super::table::Comparison;
use crate::catalog::snapshot::SnapshotTable;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation,
};

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    scopes: (Option<&str>, Option<&str>),
    context: &mut Comparison<'_>,
) {
    let Some(supplied_columns) = candidate.columns.as_ref() else {
        return;
    };
    if !relation.coverage.columns.is_proven() {
        baseline.columns.clone_from(&candidate.columns);
        comments::restore(relation, baseline, context);
        return;
    }
    let proven_columns = baseline
        .columns
        .as_mut()
        .expect("proven columns have a static inventory");
    let contradictions = bindings::contradictions(
        &relation.columns,
        |name| {
            supplied_columns
                .get(name)
                .map(|column| column.data_type.as_str())
        },
        scopes.0,
    );
    for column in &relation.columns {
        let name = pg_quote_ident(&column.name);
        let name = Some(name.as_str());
        let category = Some(Category::Columns);
        let Some(supplied) = supplied_columns.get(&column.name) else {
            context.record(
                ("column", name),
                category,
                &column.provenance,
                "presence",
                &true,
                &false,
            );
            continue;
        };
        let proven = proven_columns
            .get_mut(&column.name)
            .expect("column is present in its replay projection");
        if supplied.collation.is_some() {
            proven.collation.clone_from(&supplied.collation);
        }
        let provenance = &column.provenance;
        let uncertainty = column.type_uncertainty.as_ref();
        let unresolved = uncertainty
            .is_some_and(|uncertainty| uncertainty.possible_schemas.shadowed_enum().is_none());
        let contradictory = contradictions.get(column.name.as_str());
        let comparison = if contradictory.is_some() {
            TypeComparison::Different
        } else {
            reconcile_type(column, proven, supplied, scopes)
        };
        let type_origin = uncertainty.map_or(provenance, |uncertainty| &uncertainty.origin);
        if comparison == TypeComparison::Different {
            // An unqualified spelling can name different domains in the two sources.
            let migration_type = column
                .domain_type
                .as_ref()
                .filter(|_| uncertainty.is_none() && proven.data_type == supplied.data_type)
                .unwrap_or(&proven.data_type);
            context.record(
                ("column", name),
                category,
                type_origin,
                "dataType",
                migration_type,
                contradictory.unwrap_or(&supplied.data_type),
            );
        }
        context.record(
            ("column", name),
            category,
            provenance,
            "nullable",
            &proven.nullable,
            &supplied.nullable,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "generated",
            &proven.generated,
            &supplied.generated,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "identity",
            &proven.identity,
            &supplied.identity,
        );
        context.record(
            ("column", name),
            category,
            provenance,
            "ordinalPosition",
            &proven.ordinal_position,
            &supplied.ordinal_position,
        );
        let provenance = column.authored_comment_at().unwrap_or(provenance);
        if column.comment_uncertain.is_some() {
            proven.comment.clone_from(&supplied.comment);
        } else if !unresolved || column.authored_comment_at().is_some() {
            context.record(
                ("column", name),
                category,
                provenance,
                "comment",
                &proven.comment,
                &supplied.comment,
            );
        }
        let provenance = &column.provenance;
        let matching_type = (comparison == TypeComparison::Same
            && proven.type_uncertainty.is_none())
        .then_some(proven.data_type.as_str());
        let uncertain_observed_type = proven
            .database_type
            .as_ref()
            .map(|observed| observed.data_type.as_str());
        if !defaults::equivalent(
            &proven.default_expression,
            &supplied.default_expression,
            matching_type,
            uncertain_observed_type,
        ) {
            context.record(
                ("column", name),
                category,
                provenance,
                "defaultExpression",
                &proven.default_expression,
                &supplied.default_expression,
            );
        }
        if !generated::equivalent_generated_expression(
            &proven.generated_expression,
            &supplied.generated_expression,
            proven
                .type_uncertainty
                .is_none()
                .then_some(proven.data_type.as_str()),
            |col| {
                relation
                    .columns
                    .iter()
                    .find(|c| c.name == col)
                    .map(|c| c.data_type.as_str())
            },
        ) {
            context.record(
                ("column", name),
                category,
                provenance,
                "generatedExpression",
                &proven.generated_expression,
                &supplied.generated_expression,
            );
        }
    }
    for name in supplied_columns
        .keys()
        .filter(|name| !proven_columns.contains_key(*name))
    {
        context.record(
            ("column", Some(&pg_quote_ident(name))),
            Some(Category::Columns),
            &relation.provenance,
            "presence",
            &false,
            &true,
        );
    }
}
