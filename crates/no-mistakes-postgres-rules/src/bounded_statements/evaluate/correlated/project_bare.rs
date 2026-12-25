//! Promote `SqlPinSource::BareOuter` pins once catalog correlation proves every
//! bare identifier site refers to an enclosing row.
use super::may_read_outer;
use no_mistakes_postgres_engine::statements::{
    SqlBareRead, SqlBoundItemKind, SqlBoundQuery, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use sqlparser::tokenizer::Location;
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(super) fn project<'a>(
    inner: &'a SqlBoundQuery,
    reads: &[SqlBareRead],
    catalog: &SchemaCatalog,
) -> Cow<'a, SqlBoundQuery> {
    let outer_sites: BTreeSet<Location> = reads
        .iter()
        .filter(|read| may_read_outer(std::slice::from_ref(read), catalog))
        .flat_map(|read| read.sites.iter().copied())
        .collect();
    if outer_sites.is_empty() {
        return Cow::Borrowed(inner);
    }
    project_query(inner, &outer_sites)
}

fn project_query<'a>(
    query: &'a SqlBoundQuery,
    outer_sites: &BTreeSet<Location>,
) -> Cow<'a, SqlBoundQuery> {
    let mut projected = Cow::Borrowed(query);
    for (item_index, item) in query.items.iter().enumerate() {
        for (pin_index, pin) in item.pins.iter().enumerate() {
            match &pin.source {
                SqlPinSource::BareOuter { items, sites }
                    if !sites.is_empty() && sites.iter().all(|site| outer_sites.contains(site)) =>
                {
                    let source = if items.is_empty() {
                        SqlPinSource::Value
                    } else {
                        SqlPinSource::Items(items.clone())
                    };
                    projected.to_mut().items[item_index].pins[pin_index].source = source;
                }
                SqlPinSource::Query(sub)
                | SqlPinSource::ReadQuery(sub)
                | SqlPinSource::ArrayQuery(sub) => {
                    if let Cow::Owned(sub) = project_query(sub, outer_sites) {
                        let slot = &mut projected.to_mut().items[item_index].pins[pin_index].source;
                        *slot = match slot {
                            SqlPinSource::ArrayQuery(_) => SqlPinSource::ArrayQuery(sub),
                            SqlPinSource::ReadQuery(_) => SqlPinSource::ReadQuery(sub),
                            _ => SqlPinSource::Query(sub),
                        };
                    }
                }
                _ => {}
            }
            if pin
                .reads
                .iter()
                .any(|read| read.sites.iter().any(|site| outer_sites.contains(site)))
            {
                let reads = &mut projected.to_mut().items[item_index].pins[pin_index].reads;
                reads.retain_mut(|read| {
                    read.sites.retain(|site| !outer_sites.contains(site));
                    !read.sites.is_empty()
                });
            }
        }
        if let SqlBoundItemKind::Query(nested) = &item.kind {
            if let Cow::Owned(nested) = project_query(nested, outer_sites) {
                projected.to_mut().items[item_index].kind = SqlBoundItemKind::Query(nested);
            }
        }
    }
    projected
}
