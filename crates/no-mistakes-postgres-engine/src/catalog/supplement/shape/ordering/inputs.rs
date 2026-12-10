use crate::catalog::from_state::format_relation_key;
use crate::catalog::names::split_name;
use crate::catalog::snapshot::SnapshotTable;
use crate::catalog::supplement::shape_saved::OrderingEvidence;
use std::collections::{BTreeMap, BTreeSet};

/// Ordering-evidence inputs projected once per run: rows keyed by bare table
/// name, the schema the generator deparsed against, and the set of tables the
/// snapshot carries at all (`Some` only for ordering projections — strict
/// resolution treats a target outside it as uncovered no matter what replay
/// proved).
pub(in crate::catalog::supplement::shape) struct Inputs<'a> {
    pub(in crate::catalog::supplement::shape) tables: BTreeMap<String, &'a SnapshotTable>,
    pub(in crate::catalog::supplement::shape) schema: Option<&'a str>,
    pub(in crate::catalog::supplement::shape) present: Option<BTreeSet<String>>,
}

pub(in crate::catalog::supplement::shape) fn inputs<'a>(
    evidence: Option<&'a OrderingEvidence>,
    schema: Option<&str>,
) -> Inputs<'a> {
    let tables = evidence
        .into_iter()
        .flat_map(|evidence| evidence.snapshot().tables.iter())
        .map(|(name, table)| (split_name(name).1, table))
        .collect();
    let deparse = evidence.and_then(|evidence| evidence.snapshot().schema.as_deref());
    // `Some` even when empty — an ordering catalog with no rows still counts
    // as ordering evidence, unlike `None` for the supplement path.
    let present = evidence.map(|evidence| {
        evidence
            .snapshot()
            .tables
            .keys()
            .filter_map(|name| {
                let (_, bare) = split_name(name);
                Some(format_relation_key(deparse?, &bare, schema))
            })
            .collect()
    });
    Inputs {
        tables,
        schema: deparse,
        present,
    }
}
