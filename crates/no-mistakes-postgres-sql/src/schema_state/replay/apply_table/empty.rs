use crate::schema_state::{RelationCoverage, SchemaProvenance, SchemaRelation, SchemaRelationKind};
use std::collections::BTreeMap;

pub(in crate::schema_state::replay) fn empty_relation(
    (schema, name): (String, String),
    kind: SchemaRelationKind,
    provenance: &SchemaProvenance,
) -> SchemaRelation {
    SchemaRelation {
        schema,
        name,
        kind,
        foreign_server: None,
        partition_rename: None,
        temporary: false,
        partition_of: None,
        unresolved_partition_parent: None,
        partition_default: false,
        inherited_from: Vec::new(),
        possibly_absent: false,
        possible_replacements: Vec::new(),
        replacement_only: false,
        possible_replacement_parents: Default::default(),
        partition_key: None,
        partition_key_ast: None,
        comment_uncertain: false,
        comment: None,
        comment_provenance: None,
        columns: Vec::new(),
        primary_key: None,
        unique_constraints: BTreeMap::new(),
        foreign_keys: BTreeMap::new(),
        check_constraints: BTreeMap::new(),
        indexes: BTreeMap::new(),
        view: None,
        triggers: BTreeMap::new(),
        policies: BTreeMap::new(),
        row_security_enabled: false,
        row_security_provenance: None,
        row_security_forced: false,
        coverage: RelationCoverage::proven(),
        provenance: provenance.clone(),
    }
}
