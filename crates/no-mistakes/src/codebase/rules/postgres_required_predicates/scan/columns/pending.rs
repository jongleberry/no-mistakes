use super::aliases::Occurrence;
use crate::codebase::postgres::{SchemaCatalog, SqlRelationPredicateFact};
use std::collections::BTreeSet;

pub(super) fn resolve_unqualified(
    target: &Occurrence<'_>,
    peers: &[Occurrence<'_>],
    catalog: &SchemaCatalog,
    column: &str,
    mut version_dependent: bool,
    present: &mut BTreeSet<String>,
    uncertain: &mut BTreeSet<String>,
) {
    let Some(physical) = target.physical_name(column) else {
        return;
    };
    let blocked = peers
        .iter()
        .any(|peer| match peer.has_column(catalog, column) {
            Some(present) => present,
            None if peer.has_version_dependent_columns(catalog)
                || peer.has_unresolved_aliases() =>
            {
                version_dependent = true;
                false
            }
            None => true,
        });
    if blocked {
        return;
    }
    if !version_dependent {
        present.insert(physical.to_owned());
    } else if target.has_column(catalog, column) != Some(false) {
        uncertain.insert(physical.to_owned());
    }
}

pub(super) fn record_absent_catalog(
    target: &Occurrence<'_>,
    pending: &[(String, bool, Vec<String>)],
    uncertain: &mut BTreeSet<String>,
) {
    for (column, qualified, _) in pending {
        if *qualified {
            if let Some(physical) = target.physical_name(column) {
                uncertain.insert(physical.to_owned());
            }
        }
    }
}

pub(super) fn apply_inner_scope(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: Option<&SchemaCatalog>,
    columns: &mut super::EffectiveColumns,
) {
    let Some(inner) = &relations[index].inner_scope_predicates else {
        return;
    };
    let inner_target = Occurrence::new(&relations[index], catalog);
    if inner_target.has_unresolved_aliases() {
        columns.unresolved_alias |= super::aliases::record_inner_unresolved_aliases(
            &relations[index],
            inner,
            catalog,
            &inner_target,
            &mut columns.uncertain,
        );
    }
    columns.present.extend(
        inner
            .constrained_columns
            .iter()
            .filter_map(|column| inner_target.physical_name(column).map(str::to_owned)),
    );
    let Some(catalog) = catalog else {
        record_absent_catalog(&inner_target, &inner.pending_comparisons, &mut columns.uncertain);
        return;
    };
    if inner.unqualified_columns.is_empty() && inner.pending_comparisons.is_empty() {
        return;
    }
    let inner_peers: Vec<_> = relations
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .map(|(_, other)| Occurrence::new(other, Some(catalog)))
        .collect();
    for column in &inner.unqualified_columns {
        resolve_unqualified(
            &inner_target,
            &inner_peers,
            catalog,
            column,
            false,
            &mut columns.present,
            &mut columns.uncertain,
        );
    }
    resolve_pending_list(
        &inner_target,
        &inner_peers,
        catalog,
        &inner.pending_comparisons,
        &mut columns.present,
        &mut columns.uncertain,
    );
}

pub(super) fn resolve_pending_comparisons(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    target: &Occurrence<'_>,
    peers: &[Occurrence<'_>],
    catalog: &SchemaCatalog,
    present: &mut BTreeSet<String>,
    uncertain: &mut BTreeSet<String>,
) {
    let relation = &relations[index];
    resolve_pending_list(
        target,
        peers,
        catalog,
        &relation.pending_comparisons,
        present,
        uncertain,
    );
    let target_version_dependent = target.has_version_dependent_columns(catalog);
    for (column, peer_indices, rhs_idents) in &relation.join_scoped_columns {
        let Some(rhs_uncertain) =
            rhs_status(target, rhs_idents, catalog, target_version_dependent)
        else {
            continue;
        };
        let group_peers: Vec<_> = peer_indices
            .iter()
            .copied()
            .filter(|&peer_index| peer_index < relations.len())
            .map(|peer_index| Occurrence::with_join(relations, peer_index, Some(catalog)))
            .collect();
        resolve_unqualified(
            target,
            &group_peers,
            catalog,
            column,
            rhs_uncertain,
            present,
            uncertain,
        );
    }
}

fn resolve_pending_list(
    target: &Occurrence<'_>,
    peers: &[Occurrence<'_>],
    catalog: &SchemaCatalog,
    list: &[(String, bool, Vec<String>)],
    present: &mut BTreeSet<String>,
    uncertain: &mut BTreeSet<String>,
) {
    let target_version_dependent = target.has_version_dependent_columns(catalog);
    for (column, qualified, rhs_idents) in list {
        let Some(rhs_uncertain) =
            rhs_status(target, rhs_idents, catalog, target_version_dependent)
        else {
            continue;
        };
        if *qualified {
            if let Some(physical) = target.physical_name(column) {
                if !rhs_uncertain {
                    present.insert(physical.to_owned());
                } else if target.has_column(catalog, column) != Some(false) {
                    uncertain.insert(physical.to_owned());
                }
            }
        } else {
            resolve_unqualified(target, peers, catalog, column, rhs_uncertain, present, uncertain);
        }
    }
}

fn rhs_status(
    target: &Occurrence<'_>,
    rhs_idents: &[String],
    catalog: &SchemaCatalog,
    target_version_dependent: bool,
) -> Option<bool> {
    let mut rhs_uncertain = false;
    for ident in rhs_idents {
        match target.has_column(catalog, ident) {
            Some(false) => {}
            None if target_version_dependent => rhs_uncertain = true,
            _ => return None,
        }
    }
    Some(rhs_uncertain)
}
