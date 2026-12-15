use crate::schema_state::replay::alter;
use crate::schema_state::replay::auxiliary::domains::RoleDomain;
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

mod operators;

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

pub(super) fn drop_named_types(
    state: &mut SchemaState,
    enumeration: Option<&RelationKey>,
    domains: &BTreeSet<RelationKey>,
    possible: &BTreeSet<RelationKey>,
    role_domain: Option<&RoleDomain>,
    at: &SchemaProvenance,
) {
    drop_expressions(
        state,
        DroppedObject::NamedTypes {
            enumeration,
            domains,
            possible,
            role_domain,
        },
        at,
    );
}

pub(super) fn invalidate_untracked_function(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    cascade: bool,
    at: &SchemaProvenance,
) {
    drop_expressions(state, DroppedObject::UntrackedFunction(name, cascade), at);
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
    let mut gaps = Vec::new();
    let mut uncertain_partitions = Vec::new();
    for (key, relation) in &mut state.relations {
        let mut inspect = Inspection {
            object,
            unknown: BTreeSet::new(),
            columns: relation
                .columns
                .iter()
                .filter(|_| relation.coverage.columns.is_proven())
                .map(|col| {
                    let argument = col.domain_type.as_ref().unwrap_or(&col.data_type);
                    (col.name.clone(), argument.clone())
                })
                .collect(),
        };
        inspect.drop_local(key, relation, &mut dependencies);
        // A possible type cascade can compromise key proofs. Policy and trigger
        // expressions leave query facts intact, as do routine-only gaps.
        if matches!(
            object,
            DroppedObject::NamedTypes { .. } | DroppedObject::UntrackedType(_)
        ) && inspect
            .unknown
            .iter()
            .any(|category| matches!(category, Cat::Constraints | Cat::Indexes | Cat::Partitions))
        {
            let categories = if inspect.unknown.contains(&Cat::Partitions) {
                Cat::ALL.to_vec()
            } else {
                inspect.unknown.iter().copied().collect()
            };
            gaps.push((key.clone(), categories));
        }
        for &category in &inspect.unknown {
            mark_uncertain(relation, category, &inspect.unknown, reason, at);
            if category == Cat::Partitions {
                uncertain_partitions.push(key.clone());
                for affected in Cat::ALL {
                    relation.mark_unknown(affected, reason, at);
                }
            }
        }
    }
    for root in uncertain_partitions {
        for key in super::super::super::resolve::descendant_closure(state, root, false)
            .into_iter()
            .skip(1)
        {
            gaps.push((key.clone(), Cat::ALL.to_vec()));
            let relation = state.relations.get_mut(&key).expect("existing partition");
            for category in Cat::ALL {
                relation.mark_unknown(category, reason, at);
            }
        }
    }
    for (key, categories) in gaps {
        super::super::super::resolve::record_query_catalog_gap(state, key, &categories, reason, at);
    }
    for (table, name) in dependencies.indexes {
        state.sync_relation_namespace(&table);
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

fn mark_uncertain(
    relation: &mut crate::schema_state::SchemaRelation,
    category: Cat,
    unknown: &BTreeSet<Cat>,
    reason: &str,
    at: &SchemaProvenance,
) {
    // Generated column dependencies can invalidate more than the CHECKs.
    let checks_only = category == Cat::Constraints
        && !unknown.contains(&Cat::Columns)
        && (relation.coverage.constraints.is_proven()
            || relation.coverage.only_possible_check_drops());
    if !checks_only {
        relation.mark_unknown(category, reason, at);
    } else {
        relation
            .coverage
            .mark_non_primary_constraint_unknown(reason, at);
        if let crate::schema_state::CategoryCoverage::Unknown { removal_only, .. } =
            &mut relation.coverage.constraints
        {
            *removal_only = true;
        }
    }
}
