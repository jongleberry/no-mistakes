//! Whether a bare outer read can fix a unique key (or projected view key) via
//! `=`, `IN`, or `IS NOT DISTINCT FROM`.
use super::super::super::view_bounds::ViewBounds;
use super::super::keys::candidate_fixes_key;
use super::super::{may_read_outer, ownership};
use no_mistakes_postgres_engine::statements::{
    SqlBareRead, SqlBoundItemKind, SqlBoundQuery, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use sqlparser::tokenizer::Location;
use std::collections::BTreeSet;

pub(super) fn hides_key(
    query: &SqlBoundQuery,
    reads: &[SqlBareRead],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> bool {
    let outer_sites: BTreeSet<Location> = reads
        .iter()
        .filter(|read| may_read_outer(std::slice::from_ref(read), catalog))
        .flat_map(|read| read.sites.iter().copied())
        .collect();
    if outer_sites.is_empty() {
        return false;
    }
    query_hides_key(query, &outer_sites, catalog, views)
}

fn query_hides_key(
    query: &SqlBoundQuery,
    outer_sites: &BTreeSet<Location>,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> bool {
    let needs_owners = query.items.iter().any(|item| {
        item.bare_pin_candidates.iter().any(|candidate| {
            candidate.unqualified_candidate
                && candidate
                    .sites
                    .iter()
                    .any(|site| outer_sites.contains(site))
        })
    });
    let owners = needs_owners.then(|| ownership::owners(&query.items, catalog));
    for (item_index, item) in query.items.iter().enumerate() {
        match &item.kind {
            SqlBoundItemKind::Table(name) => {
                for candidate in &item.bare_pin_candidates {
                    if !candidate
                        .sites
                        .iter()
                        .any(|site| outer_sites.contains(site))
                    {
                        continue;
                    }
                    if candidate.unqualified_candidate
                        && owners.as_ref().is_some_and(|owners| {
                            owners.get(&candidate.column) != Some(&item_index)
                        })
                    {
                        continue;
                    }
                    if candidate_fixes_key(item, name, candidate, catalog, views) {
                        return true;
                    }
                }
            }
            SqlBoundItemKind::Query(nested)
                if query_hides_key(nested, outer_sites, catalog, views) =>
            {
                return true;
            }
            _ => {}
        }
        for pin in &item.pins {
            if let SqlPinSource::Query(sub)
            | SqlPinSource::ReadQuery(sub)
            | SqlPinSource::ArrayQuery(sub) = &pin.source
            {
                if query_hides_key(sub, outer_sites, catalog, views) {
                    return true;
                }
            }
        }
    }
    false
}
