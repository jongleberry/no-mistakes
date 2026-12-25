//! Conditions on a derived table's output that no base column answers.
use crate::statements::{SqlBoundItem, SqlBoundItemKind, SqlBoundQuery, SqlPinSource};

/// A pin that was copied onto its base column is not a separate bound here. The subquery of one
/// copied nowhere stays to be judged, unless every arm rejected it as constant `NULL`.
pub(super) fn keep_queries(item: &mut SqlBoundItem, null_rejected: &[usize]) {
    let SqlBoundItemKind::Query(query) = &item.kind else {
        return;
    };
    let mut index = 0;
    item.pins.retain(|pin| {
        let current = index;
        index += 1;
        !null_rejected.contains(&current)
            && matches!(
                pin.source,
                SqlPinSource::Query(_) | SqlPinSource::ReadQuery(_) | SqlPinSource::ArrayQuery(_)
            )
            && !copied(query, &pin.source)
    });
}

fn copied(query: &SqlBoundQuery, source: &SqlPinSource) -> bool {
    query.items.iter().any(|item| {
        item.pins.iter().any(|pin| pin.source == *source)
            || matches!(&item.kind, SqlBoundItemKind::Query(inner) if copied(inner, source))
    })
}
