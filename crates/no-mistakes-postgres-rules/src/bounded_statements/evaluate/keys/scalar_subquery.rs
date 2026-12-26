//! Sibling outer-row dependencies for scalar subqueries that fix a unique key.
use super::super::qualified;
use no_mistakes_postgres_engine::catalog::decoded_parts;
use no_mistakes_postgres_engine::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;

pub(super) fn dependencies(
    pin: &SqlBoundPin,
    items: &[SqlBoundItem],
    item_index: usize,
    catalog: &SchemaCatalog,
) -> Option<Vec<usize>> {
    if !qualified::reads_outer(&pin.qualified_reads, catalog) {
        return Some(Vec::new());
    }
    if !super::super::outer_reads::all_local(&pin.reads, catalog) {
        return None;
    }
    if !matches!(
        pin.source,
        SqlPinSource::Value | SqlPinSource::Items(_) | SqlPinSource::Array { .. }
    ) {
        return None;
    }
    let mut deps = Vec::new();
    for read in &pin.qualified_reads {
        if !qualified::reads_outer(std::slice::from_ref(read), catalog) {
            continue;
        }
        if read.scopes.is_empty()
            || read.scopes.iter().any(|scope| {
                scope.unknown
                    || scope.tables.iter().any(|table| {
                        catalog.relation(table).is_none() && catalog.view_relation(table).is_none()
                    })
            })
        {
            return None;
        }
        let owner = unique_owner(&read.qualifier, items)?;
        if owner == item_index {
            return None;
        }
        deps.push(owner);
    }
    deps.sort_unstable();
    deps.dedup();
    Some(deps)
}

fn unique_owner(raw_qualifier: &str, items: &[SqlBoundItem]) -> Option<usize> {
    let qualifier = decoded_parts(raw_qualifier);
    let mut owners = items
        .iter()
        .enumerate()
        .filter(|(_, source)| {
            if qualifier.len() == 1 && source.alias.as_ref() == qualifier.first() {
                return true;
            }
            matches!(
                &source.kind,
                SqlBoundItemKind::Table(name)
                    if !source.alias_explicit && decoded_parts(name) == qualifier
            )
        })
        .map(|(index, _)| index);
    let owner = owners.next()?;
    owners.next().is_none().then_some(owner)
}

pub(super) fn merge(mut base: Vec<usize>, extra: Vec<usize>) -> Vec<usize> {
    if !extra.is_empty() {
        base.extend(extra);
        base.sort_unstable();
        base.dedup();
    }
    base
}

/// Preserve finite-domain fills proven without outer scalar-subquery dependencies.
pub(super) fn copy_domain_fills(
    prepared: &mut [Vec<Vec<Vec<Vec<usize>>>>],
    domain_prepared: &[Vec<Vec<Vec<Vec<usize>>>>],
    widths: &[Vec<Vec<Option<u64>>>],
) {
    for (alt, keys) in widths.iter().enumerate() {
        for key in 0..keys.len() {
            for col in 0..prepared[alt][key].len() {
                if domain_prepared[alt][key][col].iter().any(Vec::is_empty)
                    && !prepared[alt][key][col].iter().any(Vec::is_empty)
                {
                    prepared[alt][key][col].push(Vec::new());
                }
            }
        }
    }
}
