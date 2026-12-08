use crate::schema_state::replay::alter;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaFunctionKey, SchemaProvenance, SchemaState,
    SqlQualifiedName,
};
use std::collections::BTreeSet;

type RelationKey = (String, String);
mod arguments;
use arguments::DroppedObject;
mod inspection;
use inspection::Inspection;

#[derive(Default)]
struct Dependencies {
    tables: Vec<RelationKey>,
    indexes: Vec<(RelationKey, String)>,
    columns: Vec<(RelationKey, String)>,
}

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    introduced_at: Option<&SchemaProvenance>,
    at: &SchemaProvenance,
) {
    let overloaded = state
        .functions
        .keys()
        .any(|candidate| candidate.schema == key.schema && candidate.name == key.name);
    drop_expressions(
        state,
        DroppedObject::Function {
            key,
            overloaded,
            introduced_at,
        },
        at,
    );
}

pub(super) fn drop_enum(state: &mut SchemaState, key: &RelationKey, at: &SchemaProvenance) {
    drop_expressions(state, DroppedObject::Enum(key), at);
}

pub(super) fn invalidate_untracked_function(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    drop_expressions(state, DroppedObject::UntrackedFunction(name), at);
}

pub(super) fn invalidate_untracked_type(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    drop_expressions(state, DroppedObject::UntrackedType(name), at);
}

fn drop_expressions(state: &mut SchemaState, object: DroppedObject<'_>, at: &SchemaProvenance) {
    let reason = object.reason();
    let mut dependencies = Dependencies::default();
    let mut uncertain_partitions = Vec::new();
    for (key, relation) in &mut state.relations {
        let mut inspect = Inspection {
            object,
            unknown: BTreeSet::new(),
            columns: relation
                .columns
                .iter()
                .filter(|_| relation.coverage.columns.is_proven())
                .map(|col| (col.name.clone(), col.data_type.clone()))
                .collect(),
        };
        inspect.drop_local(key, relation, &mut dependencies);
        for category in inspect.unknown {
            relation.coverage.mark_unknown(category, reason, at);
            if category == Cat::Partitions {
                uncertain_partitions.push(key.clone());
                for affected in Cat::ALL {
                    relation.coverage.mark_unknown(affected, reason, at);
                }
            }
        }
    }
    for root in uncertain_partitions {
        for key in super::super::super::resolve::descendant_closure(state, root, false)
            .into_iter()
            .skip(1)
        {
            let relation = state.relations.get_mut(&key).expect("existing partition");
            for category in Cat::ALL {
                relation.coverage.mark_unknown(category, reason, at);
            }
        }
    }
    for (table, name) in dependencies.indexes {
        state.index_owners.remove(&table, &name);
        alter::drop_partition_indexes(state, &table, &name);
    }
    for (table, column) in dependencies.columns {
        alter::drop_column_cascade(state, &table, &column, at);
    }
    for key in dependencies.tables {
        if state.relations.contains_key(&key) {
            let target = crate::schema_state::SqlQualifiedName {
                schema: Some(key.0),
                name: key.1,
            };
            super::super::super::apply_table::drop_table(state, &target, true, true, at);
        }
    }
}
