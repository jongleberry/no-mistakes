use super::table::Comparison;
use crate::catalog::normalize_expression;
use crate::catalog::snapshot::SnapshotTable;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation,
};

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
    if !relation.coverage.columns.is_proven() {
        baseline.columns.clone_from(&candidate.columns);
        return;
    }
    for column in &relation.columns {
        let name = pg_quote_ident(&column.name);
        let name = Some(name.as_str());
        let category = Some(Category::Columns);
        let proven = &baseline.columns[&column.name];
        let Some(supplied) = candidate.columns.get(&column.name) else {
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
        let provenance = &column.provenance;
        context.record(
            ("column", name),
            category,
            provenance,
            "dataType",
            &proven.data_type,
            &supplied.data_type,
        );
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
        let provenance = column.comment_provenance.as_ref().unwrap_or(provenance);
        context.record(
            ("column", name),
            category,
            provenance,
            "comment",
            &proven.comment,
            &supplied.comment,
        );
        let provenance = &column.provenance;
        for (field, known, supplied) in [
            (
                "defaultExpression",
                &proven.default_expression,
                &supplied.default_expression,
            ),
            (
                "generatedExpression",
                &proven.generated_expression,
                &supplied.generated_expression,
            ),
        ] {
            if expression(known) != expression(supplied) {
                context.record(
                    ("column", name),
                    category,
                    provenance,
                    field,
                    known,
                    supplied,
                );
            }
        }
    }
    for name in candidate
        .columns
        .keys()
        .filter(|name| !baseline.columns.contains_key(*name))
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

pub(super) fn expression(value: &Option<String>) -> Option<String> {
    value.as_deref().map(normalize_expression)
}
