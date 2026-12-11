use super::{Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::objects::InheritanceParentCandidates;

pub(in crate::schema_state::replay::alter) fn set_inheritance(
    state: &mut SchemaState,
    child: RelationKey,
    parent_name: &SqlQualifiedName,
    inherit: bool,
    provenance: &SchemaProvenance,
) {
    if !inherit {
        super::super::super::scope::allow_detached_replacement(state, &child, parent_name);
    }
    let Some(parent) = super::super::super::possible_tables::inheritance_parent(
        state,
        &child,
        parent_name,
        inherit,
    ) else {
        let target = SqlQualifiedName {
            schema: Some(child.0),
            name: child.1,
        };
        super::super::super::resolve::apply_scoped_opaque(
            state,
            &target,
            &[Cat::Partitions],
            "inheritance parent cannot be resolved",
            provenance,
        );
        return;
    };
    if inherit && !state.relations[&child].possible_replacements.is_empty() {
        let group =
            super::super::super::possible_tables::replacement_parent_bindings(state, parent_name);
        if !group.may_survive_without_known_parent
            && matches!(group.keys.as_slice(), [key] if key == &parent)
        {
            require_replacement_parent(state, &child, group);
        }
    }
    let (parent_columns, parent_checks) = {
        let relation = &state.relations[&parent];
        (
            relation
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect::<std::collections::BTreeSet<_>>(),
            relation
                .check_constraints
                .values()
                .filter(|check| !check.no_inherit)
                .map(|check| check.name.clone())
                .collect::<std::collections::BTreeSet<_>>(),
        )
    };
    if inherit == state.relations[&child].inherited_from.contains(&parent) {
        return;
    }
    if !inherit {
        retain_orphaned_not_null(state, &child, &parent);
    }
    let relation = state
        .relations
        .get_mut(&child)
        .expect("existing mutation target");
    if inherit {
        relation.inherited_from.push(parent);
    } else {
        relation
            .inherited_from
            .retain(|candidate| candidate != &parent);
    }
    for column in &mut relation.columns {
        if parent_columns.contains(&column.name) {
            update_inheritance(&mut column.inheritance_count, &mut column.local, inherit);
        }
    }
    for check in relation.check_constraints.values_mut() {
        if parent_checks.contains(&check.name) {
            update_inheritance(&mut check.inheritance_count, &mut check.local, inherit);
        }
    }
}

fn require_replacement_parent(
    state: &mut SchemaState,
    child: &RelationKey,
    group: InheritanceParentCandidates,
) {
    let relation = state.relations.get_mut(child).expect("known child");
    for replacement in &mut relation.possible_replacements {
        if !replacement.inheritance_parent_candidates.contains(&group) {
            replacement
                .inheritance_parent_candidates
                .push(group.clone());
        }
    }
    relation.refresh_replacement_parents();
}

fn update_inheritance(count: &mut usize, local: &mut bool, inherit: bool) {
    if inherit {
        *count += 1;
    } else {
        *count = count.saturating_sub(1);
        *local |= *count == 0;
    }
}

fn retain_orphaned_not_null(state: &mut SchemaState, child: &RelationKey, parent: &RelationKey) {
    let supplies_not_null = |column: &&crate::schema_state::SchemaColumn| {
        !column.nullable && !column.not_null_no_inherit
    };
    let retained: std::collections::BTreeSet<_> = state.relations[child]
        .inherited_from
        .iter()
        .filter(|candidate| *candidate != parent)
        .flat_map(|key| {
            state
                .relations
                .get(key)
                .into_iter()
                .flat_map(|relation| &relation.columns)
        })
        .filter(supplies_not_null)
        .map(|column| &column.name)
        .collect();
    let orphaned: std::collections::BTreeSet<_> = state.relations[parent]
        .columns
        .iter()
        .filter(supplies_not_null)
        .filter(|column| !retained.contains(&column.name))
        .map(|column| column.name.clone())
        .collect();
    let relation = state.relations.get_mut(child).expect("known child");
    for column in &mut relation.columns {
        if orphaned.contains(&column.name) {
            column.local_not_null = true;
        }
    }
}

/// Updates the alternative edges and reports whether the primary edge also matches.
pub(super) fn detach_replacements(
    state: &mut SchemaState,
    key: &RelationKey,
    parent: &RelationKey,
    conditional: bool,
) -> bool {
    let relation = state
        .relations
        .get_mut(key)
        .expect("existing partition target");
    if conditional {
        let detached: Vec<_> = relation
            .possible_replacements
            .iter()
            .filter(|replacement| replacement.partition_of.as_ref() == Some(parent))
            .cloned()
            .map(|mut replacement| {
                replacement.partition_of = None;
                replacement
            })
            .collect();
        for replacement in detached {
            if !relation.possible_replacements.contains(&replacement) {
                relation.possible_replacements.push(replacement);
            }
        }
    } else {
        for replacement in &mut relation.possible_replacements {
            if replacement.partition_of.as_ref() == Some(parent) {
                replacement.partition_of = None;
            }
        }
        relation.refresh_replacement_parents();
    }
    relation.partition_of.as_ref() == Some(parent)
}
