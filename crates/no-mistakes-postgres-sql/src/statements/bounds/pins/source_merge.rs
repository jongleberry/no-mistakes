use super::Sourced;
use crate::statements::{SqlBareRead, SqlPinSource, SqlQualifiedRead};
use std::collections::BTreeSet;

/// An `IN` list is sized by the caller, plus whatever other items its elements name.
pub(super) fn merge(sources: Vec<Sourced>) -> Sourced {
    let mut reads: Vec<SqlBareRead> = Vec::new();
    let mut qualified_reads: Vec<SqlQualifiedRead> = Vec::new();
    let mut items: BTreeSet<usize> = BTreeSet::new();
    let mut sites = Vec::new();
    for sourced in sources {
        reads.extend(sourced.reads);
        qualified_reads.extend(sourced.qualified_reads);
        match sourced.source {
            SqlPinSource::Items(named) => items.extend(named),
            SqlPinSource::BareOuter {
                items: named,
                sites: bare,
            } => {
                items.extend(named);
                sites.extend(bare);
            }
            _ => {}
        }
    }
    normalize_reads(&mut reads);
    qualified_reads.sort();
    qualified_reads.dedup();
    sites.sort();
    sites.dedup();
    let source = if !sites.is_empty() {
        SqlPinSource::BareOuter {
            items: items.into_iter().collect(),
            sites,
        }
    } else if items.is_empty() {
        SqlPinSource::Value
    } else {
        SqlPinSource::Items(items.into_iter().collect())
    };
    Sourced {
        source,
        reads,
        qualified_reads,
    }
}

pub(super) fn normalize_reads(reads: &mut Vec<SqlBareRead>) {
    reads.sort();
    reads.dedup_by(|later, earlier| {
        if later.column == earlier.column && later.tables == earlier.tables {
            earlier.sites.append(&mut later.sites);
            true
        } else {
            false
        }
    });
}
