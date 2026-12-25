//! Follow a derived item's output pin into the base column that projects it.
use crate::statements::{SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlBoundQuery, SqlPinSource};
use std::collections::BTreeMap;

pub(super) fn push(items: &mut [SqlBoundItem]) {
    for item in items {
        if !matches!(item.kind, SqlBoundItemKind::Query(_)) {
            continue;
        }
        let alternatives = item.pin_alternatives;
        let aliases = item.column_aliases.clone();
        let mut null_rejected = Vec::new();
        if let SqlBoundItemKind::Query(query) = &mut item.kind {
            let mut planned: BTreeMap<Vec<usize>, Vec<(String, SqlBoundPin)>> = BTreeMap::new();
            let mut rejections = Vec::new();
            for (pin_index, pin) in item.pins.iter().enumerate().filter(|(_, p)| portable(p)) {
                let Some(column) = expression::column(pin) else {
                    continue;
                };
                let Some(ordinal) = ordinal(query, &aliases, &column) else {
                    outputs::wildcard(query, &aliases, &column, pin, &mut planned);
                    continue;
                };
                let mut path = Vec::new();
                if plan(
                    query,
                    ordinal,
                    pin,
                    &mut path,
                    &mut planned,
                    &mut rejections,
                ) {
                    null_rejected.push(pin_index);
                }
            }
            apply(query, alternatives, &planned);
            null_arm::apply(query, alternatives, &rejections);
        }
        unmapped::keep_queries(item, &null_rejected);
    }
}

fn portable(pin: &SqlBoundPin) -> bool {
    // Subquery pins with qualified reads reference this level's FROM items, so they must stay
    // on the derived item where `pin_query` sees those items. `Value` pins are still copied
    // inward, although a scalar `= (SELECT ...)` can give them such reads too.
    !pin.unqualified_candidate
        && match &pin.source {
            SqlPinSource::Value => true,
            SqlPinSource::BareOuter { items, .. } => items.is_empty(),
            SqlPinSource::Query(_) | SqlPinSource::ReadQuery(_) | SqlPinSource::ArrayQuery(_) => {
                pin.qualified_reads.is_empty()
            }
            _ => false,
        }
}

fn ordinal(query: &SqlBoundQuery, aliases: &[String], column: &str) -> Option<usize> {
    let names: Vec<Option<&str>> = if !aliases.is_empty() {
        aliases.iter().map(|name| Some(name.as_str())).collect()
    } else if query.outputs.is_empty() {
        return None;
    } else {
        query.outputs.iter().map(outputs::name).collect()
    };
    let mut found = names
        .iter()
        .enumerate()
        .filter(|(_, name)| name.as_deref() == Some(column));
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

fn plan(
    query: &SqlBoundQuery,
    output: usize,
    pin: &SqlBoundPin,
    path: &mut Vec<usize>,
    planned: &mut BTreeMap<Vec<usize>, Vec<(String, SqlBoundPin)>>,
    rejections: &mut Vec<(Vec<usize>, Option<usize>)>,
) -> bool {
    if null_arm::note(query, output, pin, path, rejections) {
        return true;
    }
    if let Some((index, column)) = query
        .outputs
        .get(output)
        .and_then(|output| output.source_column.clone())
    {
        let table = matches!(
            query.items.get(index).map(|item| &item.kind),
            Some(SqlBoundItemKind::Table(_))
        );
        if table {
            path.push(index);
            planned
                .entry(path.clone())
                .or_default()
                .push((column, pin.clone()));
            path.pop();
            return false;
        }
        let Some((inner, next)) = projected_query(query, index, &column) else {
            return false;
        };
        path.push(index);
        let null_only = plan(inner, next, pin, path, planned, rejections);
        path.pop();
        return null_only;
    }
    if !set_operation(query) || query.outputs.len() <= output {
        return false;
    }
    let (mut arms, mut all_null) = (false, true);
    for (index, item) in query.items.iter().enumerate() {
        if let SqlBoundItemKind::Query(inner) = &item.kind {
            arms = true;
            path.push(index);
            all_null &= plan(inner, output, pin, path, planned, rejections);
            path.pop();
        }
    }
    arms && all_null
}

/// `source_column` names the inner output. A caller-sized item has no output to follow.
fn projected_query<'a>(
    query: &'a SqlBoundQuery,
    index: usize,
    column: &str,
) -> Option<(&'a SqlBoundQuery, usize)> {
    let item = query.items.get(index)?;
    let SqlBoundItemKind::Query(inner) = &item.kind else {
        return None;
    };
    ordinal(inner, &item.column_aliases, column).map(|next| (inner, next))
}

fn set_operation(query: &SqlBoundQuery) -> bool {
    // Two derived tables in one FROM are not arms, even when no output has a source.
    query.items.len() >= 2
        && query.items.iter().all(|item| item.set_operation_arm)
        && query
            .outputs
            .iter()
            .all(|output| output.source_column.is_none())
}

fn apply(
    query: &mut SqlBoundQuery,
    alternatives: usize,
    planned: &BTreeMap<Vec<usize>, Vec<(String, SqlBoundPin)>>,
) {
    for (path, pins) in planned {
        let Some(item) = item_at(query, path) else {
            continue;
        };
        if !matches!(item.kind, SqlBoundItemKind::Table(_)) || item.pin_alternatives > 1 {
            continue;
        }
        if alternatives > 1 {
            item.pin_alternatives = alternatives;
        }
        for (column, pin) in pins {
            let mut copy = pin.clone();
            expression::project(&mut copy, column);
            copy.unqualified_candidate = false;
            if !item.pins.contains(&copy) {
                item.pins.push(copy);
            }
        }
    }
}

fn item_at<'a>(query: &'a mut SqlBoundQuery, path: &[usize]) -> Option<&'a mut SqlBoundItem> {
    let (&index, rest) = path.split_first()?;
    let item = query.items.get_mut(index)?;
    if rest.is_empty() {
        return Some(item);
    }
    match &mut item.kind {
        SqlBoundItemKind::Query(inner) => item_at(inner, rest),
        _ => None,
    }
}

mod expression;
mod null_arm;
mod outputs;
mod unmapped;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
