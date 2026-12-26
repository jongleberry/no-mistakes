use super::substitute::substitute_target_columns;
use no_mistakes_postgres_engine::{
    order_prefix_matches, CanonicalIndex, CanonicalOrderKey, ResolvedArbiter, SchemaCatalog,
};
use no_mistakes_postgres_sql::{
    analyze_conflict_inserts_with_binds, SqlConflictInsertFact, SqlConflictTarget,
    SqlInsertSourceShape,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

mod order;
mod sql;
pub use order::finding;
pub use sql::{contains_insert_conflict, sql_statements};
pub fn findings_for_sql(
    file: &str,
    line: usize,
    sql: &str,
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
) -> Vec<RuleFinding> {
    findings_for_sql_with_binds(file, line, sql, &[], catalog, fail_unanalyzable)
}

/// `binds` are recovered template-interpolation positions within `sql`.
pub fn findings_for_sql_with_binds(
    file: &str,
    line: usize,
    sql: &str,
    binds: &[(u32, u32)],
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
) -> Vec<RuleFinding> {
    let inserts = match analyze_conflict_inserts_with_binds(sql, binds) {
        Ok(inserts) => inserts,
        Err(_) if fail_unanalyzable && contains_insert_conflict(sql) => {
            return vec![finding(
                file,
                line,
                "unanalyzable-sql",
                "keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked",
            )]
        }
        Err(_) => return Vec::new(),
    };
    findings_for_inserts(file, line, &inserts, catalog, fail_unanalyzable)
        .into_iter()
        .map(|(_, finding)| finding)
        .collect()
}

pub fn findings_for_inserts(
    file: &str,
    line: usize,
    inserts: &[SqlConflictInsertFact],
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
) -> Vec<(usize, RuleFinding)> {
    inserts
        .iter()
        .enumerate()
        .filter(|(_, insert)| {
            insert.source.multi_row
                && !insert.session_private
                && (matches!(insert.target, SqlConflictTarget::Targetless)
                    || !catalog.has_skipped_table(&insert.table))
                && !order::pins_one_row(insert, catalog)
        })
        .filter_map(|(index, insert)| {
            finding_for_insert(file, line, insert.clone(), catalog, fail_unanalyzable)
                .map(|finding| (index, finding))
        })
        .collect()
}

fn finding_for_insert(
    file: &str,
    line: usize,
    insert: SqlConflictInsertFact,
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
) -> Option<RuleFinding> {
    let (arbiter, target_is_ordered) = match &insert.target {
        SqlConflictTarget::Targetless => {
            return Some(finding(
                file,
                line,
                "targetless-arbiter",
                "multi-row ON CONFLICT DO NOTHING needs an explicit conflict target; targetless DO NOTHING can arbitrate different unique or exclusion constraints",
            ));
        }
        SqlConflictTarget::Columns {
            expressions,
            predicate,
        } => (
            catalog.resolve_columns(&insert.table, expressions, predicate.as_deref()),
            Some(expressions),
        ),
        SqlConflictTarget::Constraint(name) => {
            (catalog.resolve_constraint(&insert.table, name), None)
        }
    };
    let index = match arbiter {
        ResolvedArbiter::Exact(index) => index,
        ResolvedArbiter::Ambiguous => {
            return Some(finding(
                file,
                line,
                "ambiguous-arbiter",
                "ON CONFLICT infers multiple catalog arbiters with incompatible key orders; use ON CONSTRAINT or remove the incompatible index",
            ));
        }
        ResolvedArbiter::Unresolved => {
            return Some(finding(
                file,
                line,
                "unresolved-arbiter",
                "ON CONFLICT target does not resolve to one valid, ready btree unique index in schemaCatalogPath",
            ));
        }
    };
    if let Some(target) = target_is_ordered {
        if !target_matches_catalog(target, &index) {
            return Some(finding(
                file,
                line,
                "noncanonical-target",
                "ON CONFLICT target keys must use the resolved catalog index order",
            ));
        }
    }
    let Some(expected) = expected_source_order(&index, &insert.source) else {
        return sql::unresolved_source_finding(
            file,
            line,
            insert.source.unexpanded_wildcard,
            fail_unanalyzable,
        );
    };
    // A literal or bound parameter is the same in every row, so it cannot change row order.
    let expected = order::without_constants(&expected, &insert.source);
    if expected.is_empty() {
        return None;
    }
    let Some(actual) = insert.source.order.as_ref() else {
        return Some(finding(
            file,
            line,
            "missing-canonical-order",
            &format!(
                "multi-row ON CONFLICT must order its INSERT source by catalog arbiter {}",
                order::display_keys(&expected)
            ),
        ));
    };
    let actual = order::without_constants(
        &order::resolve_references(actual, &insert.source),
        &insert.source,
    );
    if !order_prefix_matches(&actual, &expected, false) {
        return Some(finding(
            file,
            line,
            "noncanonical-order",
            &format!(
                "multi-row ON CONFLICT ORDER BY must begin with catalog arbiter {}",
                order::display_keys(&expected)
            ),
        ));
    }
    None
}
fn target_matches_catalog(target: &[String], index: &CanonicalIndex) -> bool {
    target.len() == index.keys.len()
        && target.iter().zip(&index.keys).all(|(actual, expected)| {
            no_mistakes_postgres_engine::expression_matches(actual, &expected.expression, false)
        })
}

fn expected_source_order(
    index: &CanonicalIndex,
    source: &SqlInsertSourceShape,
) -> Option<Vec<CanonicalOrderKey>> {
    let projections = source.projections.as_ref()?;
    index
        .keys
        .iter()
        .map(|key| {
            Some(CanonicalOrderKey {
                expression: substitute_target_columns(&key.expression, projections)?,
                ascending: key.ascending,
                nulls_first: key.nulls_first,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
