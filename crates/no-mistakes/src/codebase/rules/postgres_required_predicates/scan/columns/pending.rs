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
            None if peer.has_version_dependent_columns(catalog) => {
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

pub(super) fn resolve_pending_comparisons(
    relation: &SqlRelationPredicateFact,
    target: &Occurrence<'_>,
    peers: &[Occurrence<'_>],
    catalog: &SchemaCatalog,
    present: &mut BTreeSet<String>,
    uncertain: &mut BTreeSet<String>,
) {
    let target_version_dependent = target.has_version_dependent_columns(catalog);
    for (column, qualified, rhs_idents) in &relation.pending_comparisons {
        let mut rhs_uncertain = false;
        let mut blocked = false;
        for ident in rhs_idents {
            match target.has_column(catalog, ident) {
                Some(false) => {}
                None if target_version_dependent => rhs_uncertain = true,
                _ => {
                    blocked = true;
                    break;
                }
            }
        }
        if blocked {
            continue;
        }
        if *qualified {
            if let Some(physical) = target.physical_name(column) {
                if !rhs_uncertain {
                    present.insert(physical.to_owned());
                } else if target.has_column(catalog, column) != Some(false) {
                    uncertain.insert(physical.to_owned());
                }
            }
        } else {
            resolve_unqualified(
                target,
                peers,
                catalog,
                column,
                rhs_uncertain,
                present,
                uncertain,
            );
        }
    }
}
