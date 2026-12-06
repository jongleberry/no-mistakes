use super::{expressions, resolve, RelationKey};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaPrimaryKey, SchemaProvenance, SchemaState,
    SchemaUniqueConstraint, SqlQualifiedName, SqlSchemaRenameIndex,
};

use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn rename(
    state: &mut SchemaState,
    views: &BTreeSet<(String, String)>,
    rename: &SqlSchemaRenameIndex,
    provenance: &SchemaProvenance,
) {
    let Some(owner) = super::super::indexes_sequences::index_owner(state, &rename.name) else {
        if !rename.if_exists || !state.opaque_statements.is_empty() {
            resolve::apply_opaque(
                state,
                None,
                &[Cat::Constraints, Cat::Indexes],
                "ALTER INDEX RENAME target cannot be resolved statically",
                provenance,
            );
        }
        return;
    };
    let constraint_backed = state.relations[&owner].indexes[&rename.name.name].constraint_backed;
    if rename.conditional {
        let target = SqlQualifiedName {
            schema: Some(owner.0),
            name: owner.1,
        };
        let categories = if constraint_backed {
            &[Cat::Constraints, Cat::Indexes][..]
        } else {
            &[Cat::Indexes][..]
        };
        resolve::apply_opaque(
            state,
            Some(&target),
            categories,
            "conditional ALTER INDEX may execute",
            provenance,
        );
        return;
    }
    rename_on_relation(state, views, &owner, &rename.name.name, &rename.new);
}

pub(super) fn promote(
    (state, views): (&mut SchemaState, &BTreeSet<(String, String)>),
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
            && (old == new || !resolve::schema_name_taken(state, Some(views), &owner.0, new))
    }) {
        rename_on_relation(state, views, owner, old, new);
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
            });
            return Some(columns);
        } else {
            relation.unique_constraints.insert(
                new.to_string(),
                SchemaUniqueConstraint {
                    name: new.to_string(),
                    columns,
                    provenance: provenance.clone(),
                },
            );
        }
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
    views: &BTreeSet<(String, String)>,
    owner: &RelationKey,
    old: &str,
    new: &str,
) {
    if old == new || resolve::schema_name_taken(state, Some(views), &owner.0, new) {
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
    index.name.clone_from(&new);
    expressions::render_index(&mut index, owner);
    local.indexes.insert(new.clone(), index);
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
