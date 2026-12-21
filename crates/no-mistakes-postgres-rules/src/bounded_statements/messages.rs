use super::{column_bounds::ColumnBound, evaluate::Offender, RULE_ID};
use no_mistakes_postgres_engine::{CatalogObjectRef, SqlBoundFact, SqlBoundKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub fn append_domain_over(text: &mut String, domain_over: Option<u64>, cap: Option<u64>) {
    if let (Some(product), Some(cap)) = (domain_over, cap) {
        text.push_str(&format!(
            "; unique-key domain product is {product}, above maxDomainRows {cap}"
        ));
    }
}

pub fn body_message(body: &str, table: &str) -> String {
    format!(
        "{body} can build an unbounded candidate pool from {table}; add a LIMIT inside the body or restrict each relation by a primary/unique key or a reviewed columnBounds key; an outer cap does not bound the body"
    )
}

pub fn offender_message(
    bound: &SqlBoundFact,
    offender: &Offender,
    domain_rows: Option<u64>,
) -> String {
    let mut text = match bound.body.as_deref() {
        Some(body) => body_message(body, &offender.table),
        None if offender.staged_key && bound.kind == SqlBoundKind::Update => format!(
            "UPDATE matches {} by primary key against staged rows in pg_temp, but the staged key count is uncapped. Process all keys in bounded batches.",
            offender.table
        ),
        None if offender.complete_set_input => format!(
            "{} can read unbounded rows from {}; bound the input with a row cap or a primary or unique key",
            if bound.kind == SqlBoundKind::Delete {
                "DELETE"
            } else {
                "UPDATE"
            },
            offender.table
        ),
        None => {
            let kind = if bound.target.is_none() {
                SqlBoundKind::Select
            } else {
                bound.kind
            };
            message(kind, &offender.table, &offender.object)
        }
    };
    append_domain_over(&mut text, offender.domain_over, domain_rows);
    text
}

pub fn message(kind: SqlBoundKind, table: &str, object: &CatalogObjectRef) -> String {
    if matches!(object, CatalogObjectRef::View(_)) {
        format!(
            "{kind:?} can read unbounded rows from view {table}; add a row cap or configure viewBounds as bounded only when its result is finite"
        )
    } else {
        match kind {
            SqlBoundKind::Select => format!(
                "SELECT can return every row of {table}; add a LIMIT, look rows up by a primary or unique key, or allow the table with a reason"
            ),
            SqlBoundKind::Update => format!(
                "UPDATE can change every row of {table}; pick the target rows in a CTE or subquery with a LIMIT, or match a primary or unique key"
            ),
            SqlBoundKind::Delete => format!(
                "DELETE can remove every row of {table}; pick the target rows in a CTE or subquery with a LIMIT, or match a primary or unique key"
            ),
        }
    }
}

pub fn unverified_column_bounds_message(
    column_bounds: &BTreeMap<String, ColumnBound>,
) -> Option<String> {
    let unverified: Vec<_> = column_bounds
        .iter()
        .filter(|(_, bound)| !bound.has_proof())
        .map(|(key, _)| key.as_str())
        .collect();
    (!unverified.is_empty()).then(|| {
        format!(
            "{} columnBounds entries rely on their written reason: {}",
            unverified.len(),
            unverified.join(", ")
        )
    })
}

pub fn finding(file: &str, line: usize, message: &str, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

#[cfg(test)]
mod tests;
