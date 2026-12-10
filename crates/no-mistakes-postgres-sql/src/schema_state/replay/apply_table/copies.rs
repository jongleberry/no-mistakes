use super::super::{
    alter::partition::{copy_indexes, CopyMode, OccupiedIndexNames},
    columns::build_column,
    names, resolve,
};
use crate::schema_state::events::{SqlSchemaCreateTable, SqlSchemaTableLike};
use crate::schema_state::model::{SchemaCoverageCategory as Cat, SchemaProvenance};
use crate::schema_state::objects::{SchemaRelation, SchemaSequence};
use crate::schema_state::SchemaState;

mod inherit;
type RelationKey = (String, String);

pub(super) struct LikeIndexCopy {
    source: RelationKey,
    provenance: SchemaProvenance,
    comments: bool,
}

pub(super) fn populate(
    state: &mut SchemaState,
    create: &SqlSchemaCreateTable,
    relation: &mut SchemaRelation,
) -> Vec<LikeIndexCopy> {
    let mut inherited = inherit::populate(state, create, relation);
    let mut indexes = Vec::new();
    let mut likes = create.likes.iter().peekable();
    for index in 0..=create.columns.len() {
        while let Some(like) = likes.next_if(|like| like.before_column == index) {
            if let Some(parent) = copy_like(state, relation, &mut inherited, like) {
                indexes.push(parent);
            }
        }
        let Some(column) = create.columns.get(index) else {
            break;
        };
        let (built, sequence) = build_column(
            state,
            &relation.schema,
            &relation.name,
            column,
            &relation.provenance,
        );
        inherited.add_column(relation, built);
        if let Some(sequence) = sequence {
            state
                .sequences
                .insert((sequence.schema.clone(), sequence.name.clone()), sequence);
        }
    }
    inherited.finish(relation);
    indexes
}

pub(super) fn indexes(
    state: &mut SchemaState,
    key: &RelationKey,
    partition_of: Option<RelationKey>,
    likes: Vec<LikeIndexCopy>,
    provenance: &SchemaProvenance,
) {
    let mut occupied = OccupiedIndexNames::default();
    if let Some(parent) = partition_of {
        copy_indexes(
            state,
            &parent,
            key,
            CopyMode::Partition,
            &mut occupied,
            provenance,
        );
    }
    for copy in likes {
        copy_indexes(
            state,
            &copy.source,
            key,
            CopyMode::Like {
                comments: copy.comments,
            },
            &mut occupied,
            &copy.provenance,
        );
    }
}

fn copy_like(
    state: &mut SchemaState,
    destination: &mut SchemaRelation,
    inherited: &mut inherit::Inherited,
    like: &SqlSchemaTableLike,
) -> Option<LikeIndexCopy> {
    let provenance = SchemaProvenance::new(&destination.provenance.file, like.line);
    let source_key = resolve::relation_key(state, &like.source);
    let source = source_key.as_ref().and_then(|key| state.relations.get(key));
    let reason = "LIKE source schema is missing or has unknown coverage";
    let missing =
        |category| source.is_none_or(|source| !source.coverage.category(category).is_proven());
    for (unknown, category) in [
        (missing(Cat::Columns), Cat::Columns),
        (
            (like.constraints && missing(Cat::Constraints))
                || (like.indexes && missing(Cat::Indexes)),
            Cat::Constraints,
        ),
        (like.indexes && missing(Cat::Indexes), Cat::Indexes),
    ] {
        if unknown {
            destination.mark_unknown(category, reason, &provenance);
        }
    }
    let source = source?;
    let mut identities = Vec::new();
    if source.coverage.columns.is_proven() {
        for mut column in source.columns.iter().cloned() {
            column.provenance = provenance.clone();
            column.local = true;
            column.local_not_null = !column.nullable;
            column.inheritance_count = 0;
            column.default_expression = column.default_expression.filter(|_| like.defaults);
            column.default_ast = column.default_ast.filter(|_| like.defaults);
            column.default_provenance = column.default_provenance.filter(|_| like.defaults);
            column.default_sequence = column.default_sequence.filter(|_| like.defaults);
            column.generated = column.generated.filter(|_| like.generated);
            column.generated_expression = column.generated_expression.filter(|_| like.generated);
            column.generated_ast = column.generated_ast.filter(|_| like.generated);
            column.generated_provenance = column.generated_provenance.filter(|_| like.generated);
            column.identity = column.identity.filter(|_| like.identity);
            column.comment = column.comment.filter(|_| like.comments);
            column.comment_provenance = column.comment.as_ref().map(|_| provenance.clone());
            if column.identity.is_some() {
                identities.push(column.name.clone());
            }
            inherited.add_column(destination, column);
        }
    }
    if like.constraints && source.coverage.constraints.is_proven() {
        copy_like_checks(destination, source, &provenance);
    }
    copy_identity_sequences(state, destination, identities, &provenance);
    source_key
        .filter(|_| like.indexes)
        .map(|source| LikeIndexCopy {
            source,
            provenance,
            comments: like.comments,
        })
}

fn copy_identity_sequences(
    state: &mut SchemaState,
    destination: &SchemaRelation,
    identities: Vec<String>,
    provenance: &SchemaProvenance,
) {
    for column in identities {
        let schema = destination.schema.clone();
        let name =
            names::allocate_schema_name(state, &schema, &destination.name, Some(&column), "seq");
        state.sequences.insert(
            (schema.clone(), name.clone()),
            SchemaSequence {
                name_uncertain: names::namespace_is_uncertain(state, &schema),
                comment: None,
                comment_provenance: None,
                schema: schema.clone(),
                name,
                owned_by: Some((schema, destination.name.clone(), column)),
                provenance: provenance.clone(),
            },
        );
    }
}

fn copy_like_checks(
    destination: &mut SchemaRelation,
    source: &SchemaRelation,
    provenance: &SchemaProvenance,
) {
    for (name, check) in &source.check_constraints {
        let mut check = check.copy_at(provenance);
        check.local = true;
        check.validated = true;
        check.inheritance_count = 0;
        if let Some(existing) = destination.check_constraints.get(name) {
            check.inheritance_count = existing.inheritance_count;
            if existing.definition != check.definition {
                destination.coverage.mark_unknown(
                    Cat::Constraints,
                    "copied CHECK definitions conflict",
                    provenance,
                );
            }
        }
        destination.check_constraints.insert(name.clone(), check);
    }
}
