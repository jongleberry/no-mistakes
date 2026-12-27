//! `ORDER BY` normalization: select aliases, positional references and constant keys.
use super::super::substitute::substitute_target_columns;
use super::super::RULE_ID;
use no_mistakes_postgres_engine::{
    catalog::normalize_identifier as normalize_catalog_identifier, CanonicalIndex,
    CanonicalOrderKey, SchemaCatalog,
};
use no_mistakes_postgres_sql::expression_is_constant;
use no_mistakes_postgres_sql::{SqlConflictInsertFact, SqlInsertSourceShape};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

mod qualify;

/// Replace a select alias or an integer position with the select-list expression it names.
pub(super) fn resolve_references(
    order: &[CanonicalOrderKey],
    source: &SqlInsertSourceShape,
) -> Vec<CanonicalOrderKey> {
    order
        .iter()
        .map(|key| {
            let expression = source
                .order_aliases
                .get(&key.expression.to_ascii_lowercase())
                .cloned()
                .or_else(|| positional(&key.expression, source))
                .unwrap_or_else(|| key.expression.clone());
            CanonicalOrderKey {
                expression: qualify::qualify_expression(&expression, source).unwrap_or(expression),
                ascending: key.ascending,
                nulls_first: key.nulls_first,
            }
        })
        .collect()
}

fn positional(expression: &str, source: &SqlInsertSourceShape) -> Option<String> {
    let position: usize = expression.parse().ok()?;
    source
        .select_list
        .as_ref()?
        .get(position.checked_sub(1)?)
        .cloned()
}

/// Map catalog arbiter keys through the source projections and qualify unambiguous bare columns.
pub(super) fn expected_source_order(
    index: &CanonicalIndex,
    source: &SqlInsertSourceShape,
) -> Option<Vec<CanonicalOrderKey>> {
    let projections = source.projections.as_ref()?;
    index
        .keys
        .iter()
        .map(|key| {
            let expression = substitute_target_columns(&key.expression, projections)?;
            Some(CanonicalOrderKey {
                expression: qualify::qualify_expression(&expression, source).unwrap_or(expression),
                ascending: key.ascending,
                nulls_first: key.nulls_first,
            })
        })
        .collect()
}

/// Drop keys that are literals, bound parameters, or select-list expressions the source
/// proved to be recovered template placeholders.
pub(super) fn without_constants(
    keys: &[CanonicalOrderKey],
    source: &SqlInsertSourceShape,
) -> Vec<CanonicalOrderKey> {
    keys.iter()
        .filter(|key| {
            !expression_is_constant(&key.expression)
                && !source.constant_projections.contains(&key.expression)
        })
        .cloned()
        .collect()
}

/// Whether every relation the source reads is bounded to at most one row, either by a catalog
/// unique key via constant and join equalities or by the definition of the CTE it names.
pub(super) fn pins_one_row(insert: &SqlConflictInsertFact, catalog: &SchemaCatalog) -> bool {
    let source = &insert.source;
    source
        .pinned_source
        .as_ref()
        .is_some_and(|group| pins_group(group, catalog))
        || (!source.cte_sources.is_empty()
            && source
                .cte_sources
                .iter()
                .all(|group| pins_group(group, catalog)))
}

fn pins_group(source: &no_mistakes_postgres_sql::SqlPinnedSource, catalog: &SchemaCatalog) -> bool {
    let mut proven: Vec<_> = source.relations.iter().map(|r| r.bounded_cte).collect();
    let mut pinned: Vec<BTreeSet<String>> = source
        .relations
        .iter()
        .map(|relation| {
            relation
                .columns
                .iter()
                .map(|column| normalize_catalog_identifier(column))
                .collect()
        })
        .collect();
    let unique_keys: Vec<Vec<Vec<String>>> = source
        .relations
        .iter()
        .map(|relation| {
            if relation.bounded_cte {
                Vec::new()
            } else {
                catalog.unique_keys_for_scan(&relation.table, relation.only)
            }
        })
        .collect();
    let equalities: Vec<(usize, String, usize, String)> = source
        .join_equalities
        .iter()
        .map(|eq| {
            (
                eq.left_relation,
                normalize_catalog_identifier(&eq.left_column),
                eq.right_relation,
                normalize_catalog_identifier(&eq.right_column),
            )
        })
        .collect();
    loop {
        let mut changed = false;
        for (index, keys) in unique_keys.iter().enumerate() {
            if !proven[index]
                && keys
                    .iter()
                    .any(|key| !key.is_empty() && key.iter().all(|col| pinned[index].contains(col)))
            {
                proven[index] = true;
                changed = true;
            }
        }
        for (left, left_col, right, right_col) in &equalities {
            if (proven[*left] || pinned[*left].contains(left_col))
                && pinned[*right].insert(right_col.clone())
            {
                changed = true;
            }
            if (proven[*right] || pinned[*right].contains(right_col))
                && pinned[*left].insert(left_col.clone())
            {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    !proven.is_empty() && proven.into_iter().all(|is_proven| is_proven)
}

pub(super) fn display_keys(keys: &[CanonicalOrderKey]) -> String {
    keys.iter()
        .map(|key| {
            format!(
                "{} {} NULLS {}",
                no_mistakes_postgres_sql::conflict::format_unnest_positions(&key.expression),
                if key.ascending { "ASC" } else { "DESC" },
                if key.nulls_first { "FIRST" } else { "LAST" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn finding(file: &str, line: usize, target: &str, message: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: message.to_string(),
        import: None,
        target: Some(target.to_string()),
    }
}
