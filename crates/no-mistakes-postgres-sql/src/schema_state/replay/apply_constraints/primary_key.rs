use super::{index_backed_name, insert_constraint_index, ConstraintIndex};
use crate::schema_state::{
    SchemaPrimaryKey, SchemaProvenance, SchemaState, SqlSchemaConstraintDef,
};

pub(super) fn apply(
    state: &mut SchemaState,
    key: &(String, String),
    constraint: &SqlSchemaConstraintDef,
    fallback: &SchemaProvenance,
) -> Option<String> {
    let SqlSchemaConstraintDef::PrimaryKey {
        name,
        columns,
        deferrable,
        include_columns,
        line,
    } = constraint
    else {
        unreachable!("only primary keys are routed here");
    };
    let provenance = SchemaProvenance::new(fallback.file.clone(), *line);
    let cname = name
        .clone()
        .unwrap_or_else(|| index_backed_name(state, key, None, "pkey"));
    let ambiguous = name.is_none() && state.possibly_moved_relation_name(&key.0, &cname);
    let possible_names = ambiguous
        .then(|| super::names::generated_primary_key_candidates(state, key))
        .flatten();
    let name_uncertain = name.is_none() && super::namespace_is_uncertain(state, &key.0);
    let creation_order = state.allocate_index_order();
    let relation = state.relations.get_mut(key).expect("known table");
    for column in &mut relation.columns {
        if columns.contains(&column.name) {
            column.local_not_null |= column.nullable;
            column.nullable = false;
        }
    }
    relation.primary_key = Some(SchemaPrimaryKey {
        name: cname.clone(),
        columns: columns.clone(),
        provenance: provenance.clone(),
        uncertain_name_base: ambiguous.then(|| key.1.clone()),
        possible_names,
    });
    if ambiguous {
        super::super::resolve::apply_additive_index_opaque(
            state,
            key.clone(),
            "primary key index name may be occupied by a conditional view move",
            &provenance,
        );
    } else {
        insert_constraint_index(
            relation,
            &cname,
            ConstraintIndex {
                columns,
                include_columns,
                primary: true,
                immediate: !*deferrable,
                nulls_not_distinct: false,
                creation_order,
                name_uncertain,
            },
            &provenance,
        );
        state.sync_relation_namespace(key);
    }
    Some(cname)
}
