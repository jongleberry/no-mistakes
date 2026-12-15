use super::{resolve_unqualified, BTreeSet, Occurrence, SchemaCatalog};
pub(super) fn resolve_pending_list(
    target: &Occurrence<'_>,
    peers: &[Occurrence<'_>],
    catalog: &SchemaCatalog,
    list: &[(String, bool, Vec<String>)],
    present: &mut BTreeSet<String>,
    uncertain: &mut BTreeSet<String>,
) {
    let target_version_dependent = target.has_version_dependent_columns(catalog);
    for (column, qualified, rhs_idents) in list {
        let Some(rhs_uncertain) = rhs_status(target, rhs_idents, catalog, target_version_dependent)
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

pub(super) fn rhs_status(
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
