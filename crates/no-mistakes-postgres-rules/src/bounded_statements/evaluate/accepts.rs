//! Accepted unique-key domain products, including nested statements.
use super::keys::Credit;
use super::Evaluation;
use no_mistakes_postgres_engine::statements::{SqlBoundItemKind, SqlBoundQuery};
use no_mistakes_postgres_engine::SchemaCatalog;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainAccept {
    pub table: String,
    pub line: usize,
    pub product: u64,
    pub cap: u64,
}

pub(super) fn collect(
    query: &SqlBoundQuery,
    bounded: &[bool],
    credits: &[Option<Credit>],
    nested: &[Option<Evaluation>],
    pin_subqueries: &[Vec<Option<Evaluation>>],
    catalog: &SchemaCatalog,
    cap: Option<u64>,
) -> Vec<DomainAccept> {
    let mut accepts = Vec::new();
    for evaluation in nested.iter().flatten() {
        accepts.extend(evaluation.accepts.iter().cloned());
    }
    for queries in pin_subqueries {
        for evaluation in queries.iter().flatten() {
            accepts.extend(evaluation.accepts.iter().cloned());
        }
    }
    let Some(cap) = cap else {
        return accepts;
    };
    for (index, item) in query.items.iter().enumerate() {
        let SqlBoundItemKind::Table(name) = &item.kind else {
            continue;
        };
        let Some(table) = catalog.bounded_relation(name) else {
            continue;
        };
        if !bounded.get(index).copied().unwrap_or(false) {
            continue;
        }
        let Some(Credit::Accept(product)) = credits.get(index).copied().flatten() else {
            continue;
        };
        accepts.push(DomainAccept {
            table: table.name.clone(),
            line: item.line,
            product,
            cap,
        });
    }
    accepts
}
