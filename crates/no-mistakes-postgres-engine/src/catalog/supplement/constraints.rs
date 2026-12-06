mod membership;

use super::table::Comparison;
use crate::catalog::normalize_expression;
use crate::catalog::snapshot::{SnapshotForeignKey, SnapshotTable};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaProvenance, SchemaRelation,
};
use serde::Serialize;
use std::collections::BTreeMap;

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
    if !relation.coverage.constraints.is_proven() {
        baseline.primary_key.clone_from(&candidate.primary_key);
        baseline.foreign_keys.clone_from(&candidate.foreign_keys);
        baseline
            .check_constraints
            .clone_from(&candidate.check_constraints);
        baseline
            .unique_constraints
            .clone_from(&candidate.unique_constraints);
        return;
    }
    let primary = relation.primary_key.as_ref();
    let primary_name = primary.map(|key| pg_quote_ident(&key.name));
    context.record(
        (
            if primary.is_some() {
                "constraint"
            } else {
                "table"
            },
            primary_name.as_deref(),
        ),
        Some(Category::Constraints),
        primary.map_or(&relation.provenance, |key| &key.provenance),
        "primaryKey",
        &baseline.primary_key.as_ref().map(|key| &key.columns),
        &candidate.primary_key.as_ref().map(|key| &key.columns),
    );
    compare_map(
        &baseline.foreign_keys,
        &candidate.foreign_keys,
        &relation.foreign_keys,
        |key| &key.provenance,
        &relation.provenance,
        foreign_key_matches,
        context,
    );
    compare_map(
        &baseline.unique_constraints,
        &candidate.unique_constraints,
        &relation.unique_constraints,
        |key| &key.provenance,
        &relation.provenance,
        PartialEq::eq,
        context,
    );
    compare_map(
        &baseline.check_constraints,
        &candidate.check_constraints,
        &relation.check_constraints,
        |key| &key.provenance,
        &relation.provenance,
        |left, right| {
            left.validated == right.validated
                && check_matches(&left.definition, &right.definition, relation, candidate)
        },
        context,
    );
}

fn compare_map<T: Serialize + PartialEq, U>(
    baseline: &BTreeMap<String, T>,
    candidate: &BTreeMap<String, T>,
    origins: &BTreeMap<String, U>,
    provenance: impl Fn(&U) -> &SchemaProvenance,
    relation_provenance: &SchemaProvenance,
    equivalent: impl Fn(&T, &T) -> bool,
    context: &mut Comparison<'_>,
) {
    for (name, origin) in origins {
        let quoted = pg_quote_ident(name);
        let known = &baseline[&quoted];
        let supplied = candidate.get(&quoted);
        if supplied.is_none_or(|supplied| !equivalent(known, supplied)) {
            context.record(
                ("constraint", Some(&quoted)),
                Some(Category::Constraints),
                provenance(origin),
                "definition",
                &Some(known),
                &supplied,
            );
        }
    }
    for (name, supplied) in candidate
        .iter()
        .filter(|(name, _)| !baseline.contains_key(*name))
    {
        context.record(
            ("constraint", Some(name)),
            Some(Category::Constraints),
            relation_provenance,
            "definition",
            &None,
            &Some(supplied),
        );
    }
}

fn check_matches(
    left: &str,
    right: &str,
    relation: &SchemaRelation,
    candidate: &SnapshotTable,
) -> bool {
    let left = check_expression(left);
    let right = check_expression(right);
    normalize_expression(left) == normalize_expression(right)
        || (relation.coverage.columns.is_proven()
            && membership::matches(left, right, |name| {
                relation
                    .columns
                    .iter()
                    .any(|column| column.name == name && column.data_type == "text")
                    && candidate
                        .columns
                        .as_ref()
                        .and_then(|columns| columns.get(name))
                        .is_some_and(|column| column.data_type == "text")
            }))
}

fn check_expression(definition: &str) -> &str {
    let definition = definition.strip_suffix(" NOT VALID").unwrap_or(definition);
    definition.strip_prefix("CHECK ").unwrap_or(definition)
}

fn foreign_key_matches(left: &SnapshotForeignKey, right: &SnapshotForeignKey) -> bool {
    left.columns == right.columns
        && left.referenced_table == right.referenced_table
        && left.referenced_columns == right.referenced_columns
        && left.on_delete.eq_ignore_ascii_case(&right.on_delete)
        && left.on_update.eq_ignore_ascii_case(&right.on_update)
        && left.validated == right.validated
        && left.deferrable == right.deferrable
}
