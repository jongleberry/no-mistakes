use super::{SchemaProvenance, SchemaRelation};
use crate::schema_state::{SchemaIndex, SchemaIndexKey};
use sqlparser::ast::{CreateIndex, IndexType, ObjectName};

pub(super) struct ConstraintIndex<'a> {
    pub columns: &'a [String],
    pub include_columns: &'a [String],
    pub primary: bool,
    pub immediate: bool,
    pub nulls_not_distinct: bool,
    pub creation_order: usize,
    pub name_uncertain: bool,
}

pub(super) fn insert_constraint_index(
    rel: &mut SchemaRelation,
    name: &str,
    constraint: ConstraintIndex<'_>,
    provenance: &SchemaProvenance,
) {
    let quote = super::super::alter::expressions::pg_ident;
    let keys = constraint
        .columns
        .iter()
        .map(|col| SchemaIndexKey {
            column: Some(col.clone()),
            expression: crate::idents::pg_quote_ident(col),
            opclass: None,
            collation: None,
            descending: false,
            nulls_first: false,
            ordering_supported: true,
        })
        .collect();
    let ast = Box::new(CreateIndex {
        name: Some(ObjectName::from(vec![quote(name)])),
        table_name: ObjectName::from(vec![quote(&rel.schema), quote(&rel.name)]),
        using: Some(IndexType::BTree),
        columns: constraint
            .columns
            .iter()
            .map(|name| quote(name).into())
            .collect(),
        unique: true,
        concurrently: false,
        r#async: false,
        if_not_exists: false,
        include: constraint
            .include_columns
            .iter()
            .map(|name| quote(name))
            .collect(),
        nulls_distinct: constraint.nulls_not_distinct.then_some(false),
        with: Vec::new(),
        predicate: None,
        index_options: Vec::new(),
        alter_options: Vec::new(),
    });
    rel.indexes.insert(
        name.to_string(),
        SchemaIndex {
            needs_explicit_validation: false,
            name_uncertain: constraint.name_uncertain,
            catalog_numeric_aliases: Default::default(),
            creation_order: constraint.creation_order,
            comment: None,
            comment_provenance: None,
            name: name.to_string(),
            access_method: "btree".to_string(),
            unique: true,
            primary: constraint.primary,
            constraint_backed: true,
            immediate: constraint.immediate,
            keys,
            include_columns: constraint.include_columns.to_vec(),
            predicate: None,
            definition: ast.to_string(),
            ast: Some(ast),
            domain_casts: Default::default(),
            partition_of: None,
            attachment_unknown: false,
            renamed_at: None,
            invalidated_at: None,
            proven: true,
            provenance: provenance.clone(),
        },
    );
}
