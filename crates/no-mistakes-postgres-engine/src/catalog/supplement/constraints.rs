mod membership;
pub(super) use membership::is_varchar_type;
pub(in crate::catalog) use membership::unwrap_varchar_cast;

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
    if relation.coverage.primary_key_proven() {
        compare_primary_key(relation, baseline, candidate, context);
    } else {
        baseline.primary_key.clone_from(&candidate.primary_key);
    }
    if !relation.coverage.non_primary_constraints_proven() {
        baseline.foreign_keys.clone_from(&candidate.foreign_keys);
        baseline
            .check_constraints
            .clone_from(&candidate.check_constraints);
        baseline
            .unique_constraints
            .clone_from(&candidate.unique_constraints);
        return;
    }
    compare_map(
        &baseline.foreign_keys,
        &candidate.foreign_keys,
        relation
            .foreign_keys
            .iter()
            .filter(|(_, key)| !inherited_leaf_key(relation, key)),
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

fn compare_primary_key(
    relation: &SchemaRelation,
    baseline: &SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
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
}

fn compare_map<'a, T: Serialize + PartialEq, U: 'a>(
    baseline: &BTreeMap<String, T>,
    candidate: &BTreeMap<String, T>,
    origins: impl IntoIterator<Item = (&'a String, &'a U)>,
    provenance: impl Fn(&U) -> &SchemaProvenance,
    relation_provenance: &SchemaProvenance,
    equivalent: impl Fn(&T, &T) -> bool,
    context: &mut Comparison<'_>,
) {
    let mut compared = std::collections::BTreeSet::new();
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
        compared.insert(quoted);
    }
    for (name, supplied) in candidate
        .iter()
        .filter(|(name, _)| !compared.contains(*name))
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
    let (left_expr, left_no_inherit) = split_check_definition(left);
    let (right_expr, right_no_inherit) = split_check_definition(right);
    if left_no_inherit != right_no_inherit {
        return false;
    }
    normalize_expression(left_expr) == normalize_expression(right_expr)
        || (relation.coverage.columns.is_proven()
            && membership::matches(left_expr, right_expr, |name| {
                let migration = relation.columns.iter().find(|column| column.name == name)?;
                let catalog = candidate.columns.as_ref()?.get(name)?;
                if candidate.visible_varchar_comparison && is_varchar_type(&catalog.data_type) {
                    return None;
                }
                super::columns::equivalent_type(&migration.data_type, &catalog.data_type)
                    .then_some(migration.data_type.as_str())
            }))
}

pub(super) fn split_check_definition(definition: &str) -> (&str, bool) {
    let definition = definition.trim();
    let definition = definition
        .strip_suffix(" NOT VALID")
        .unwrap_or(definition)
        .trim_end();
    let (definition, no_inherit) = match definition.strip_suffix(" NO INHERIT") {
        Some(rest) => (rest.trim_end(), true),
        None => (definition, false),
    };
    let definition = definition
        .strip_suffix(" NOT VALID")
        .unwrap_or(definition)
        .trim_end();
    (
        definition.strip_prefix("CHECK ").unwrap_or(definition),
        no_inherit,
    )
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

// catalog.sql omits clones on ordinary leaves. Query checks still need those keys.
pub(super) fn inherited_leaf_key(
    relation: &SchemaRelation,
    key: &no_mistakes_postgres_sql::SchemaForeignKey,
) -> bool {
    key.partition_of.is_some()
        && relation.kind != no_mistakes_postgres_sql::SchemaRelationKind::PartitionedTable
}

#[cfg(test)]
mod tests;
