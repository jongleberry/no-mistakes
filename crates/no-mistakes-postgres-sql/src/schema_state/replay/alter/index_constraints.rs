use super::{expressions, resolve, RelationKey};
use crate::schema_state::model::harmless::UNKNOWN_INDEX_RENAME;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaPrimaryKey, SchemaProvenance, SchemaState,
    SchemaUniqueConstraint, SqlQualifiedName, SqlSchemaRenameIndex,
};

pub(in crate::schema_state::replay) fn rename(
    state: &mut SchemaState,
    rename: &SqlSchemaRenameIndex,
    provenance: &SchemaProvenance,
) {
    let (owners, unambiguous) =
        super::super::indexes_sequences::feasible_index_owners(state, &rename.name);
    if owners.is_empty() {
        if !rename.if_exists || state.has_relation_opacity() {
            resolve::apply_opaque(
                state,
                None,
                &[Cat::Constraints, Cat::Indexes],
                UNKNOWN_INDEX_RENAME,
                provenance,
            );
        }
        return;
    }
    if unambiguous && !rename.conditional {
        rename_on_relation(
            state,
            &owners[0],
            &rename.name.name,
            &rename.new,
            provenance,
        );
        return;
    }
    for owner in owners {
        let constraint_backed =
            state.relations[&owner].indexes[&rename.name.name].constraint_backed;
        let categories = if constraint_backed {
            &[Cat::Constraints, Cat::Indexes][..]
        } else {
            &[Cat::Indexes][..]
        };
        resolve::mark_resolved_gap(
            state,
            owner,
            categories,
            "ALTER INDEX may rename a different index or leave it unchanged",
            provenance,
        );
    }
}

pub(super) fn promote(
    state: &mut SchemaState,
    owner: &RelationKey,
    old: &str,
    constraint_name: Option<&str>,
    primary: bool,
    deferrable: bool,
    provenance: &SchemaProvenance,
) -> Option<Vec<String>> {
    let relation = &state.relations[owner];
    let new = constraint_name.unwrap_or(old);
    let columns = relation
        .indexes
        .get(old)
        .filter(|index| {
            relation.coverage.indexes.is_proven()
                && index.unique
                && !index.constraint_backed
                && index.access_method == "btree"
                && index.predicate.is_none()
                && index
                    .keys
                    .iter()
                    .all(|key| !key.descending && !key.nulls_first && key.opclass.is_none())
        })
        .and_then(|index| {
            index
                .keys
                .iter()
                .map(|key| key.column.clone())
                .collect::<Option<Vec<_>>>()
        });
    if let Some(columns) = columns.filter(|_| {
        !super::super::apply_constraints::constraint_name_taken(relation, new)
            && (old == new || !resolve::schema_name_taken(state, &owner.0, new))
    }) {
        rename_on_relation(state, owner, old, new, provenance);
        let relation = state
            .relations
            .get_mut(owner)
            .expect("existing index owner");
        let index = relation.indexes.get_mut(new).expect("existing index");
        index.primary = primary;
        index.constraint_backed = true;
        index.immediate = !deferrable;
        if primary {
            for column in &mut relation.columns {
                if columns.contains(&column.name) {
                    column.nullable = false;
                    column.local_not_null = true;
                }
            }
            relation.primary_key = Some(SchemaPrimaryKey {
                name: new.to_string(),
                columns: columns.clone(),
                provenance: provenance.clone(),
                uncertain_name_base: None,
                possible_names: None,
            });
            return Some(columns);
        }
        relation.unique_constraints.insert(
            new.to_string(),
            SchemaUniqueConstraint {
                name: new.to_string(),
                columns,
                provenance: provenance.clone(),
            },
        );
    } else {
        let target = SqlQualifiedName {
            schema: Some(owner.0.clone()),
            name: owner.1.clone(),
        };
        let categories = if primary {
            &[Cat::Columns, Cat::Constraints, Cat::Indexes][..]
        } else {
            &[Cat::Constraints, Cat::Indexes][..]
        };
        resolve::apply_opaque(
            state,
            Some(&target),
            categories,
            "ADD CONSTRAINT USING INDEX cannot resolve an eligible unique index",
            provenance,
        );
    }
    None
}

pub(super) fn rename_on_relation(
    state: &mut SchemaState,
    owner: &RelationKey,
    old: &str,
    new: &str,
    provenance: &SchemaProvenance,
) {
    if old == new || resolve::schema_name_taken(state, &owner.0, new) {
        return;
    }
    let local = state
        .relations
        .get_mut(owner)
        .expect("existing index owner");
    let Some(mut index) = local.indexes.remove(old) else {
        return;
    };
    let new = new.to_string();
    if index.constraint_backed {
        if let Some(pk) = local.primary_key.as_mut().filter(|pk| pk.name == old) {
            pk.name.clone_from(&new);
        }
        if let Some(mut unique) = local.unique_constraints.remove(old) {
            unique.name.clone_from(&new);
            local.unique_constraints.insert(new.clone(), unique);
        }
    }
    index
        .renamed_at
        .get_or_insert_with(|| Box::new(provenance.clone()));
    index.name.clone_from(&new);
    expressions::render_index(&mut index, owner);
    local.indexes.insert(new.clone(), index);
    state.sync_relation_namespace(owner);
    for relation in state.relations.values_mut() {
        for index in relation.indexes.values_mut() {
            if let Some((schema, table, index_name)) = &mut index.partition_of {
                if *schema == owner.0 && *table == owner.1 && index_name == old {
                    index_name.clone_from(&new);
                }
            }
        }
    }
}
