mod nullability;
pub(super) use nullability::set_not_null;

use crate::schema_state::events::SqlSchemaColumnDef;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::objects::{SchemaColumn, SchemaSequence};
use crate::schema_state::SchemaState;

#[derive(Default)]
pub(super) struct TxState {
    active: bool,
    saved_search_path: Option<(Vec<String>, bool)>,
    pub(super) unknown_path: bool,
}

impl TxState {
    pub(super) fn begin(&mut self) {
        self.active = true;
    }

    pub(super) fn commit(&mut self, state: &mut SchemaState, chain: bool) {
        if let Some((saved, unknown)) = self.saved_search_path.take() {
            state.search_path = saved;
            self.unknown_path = unknown;
        }
        self.active = chain;
    }

    pub(super) fn set_unknown_path(&mut self, state: &SchemaState, local: Option<bool>) {
        if self.prepare_assignment(state, local == Some(true)) {
            self.unknown_path = true;
        }
    }

    pub(super) fn set_search_path(
        &mut self,
        state: &mut SchemaState,
        schemas: &[String],
        default: bool,
        local: bool,
        default_path: fn() -> Vec<String>,
    ) {
        if !self.prepare_assignment(state, local) {
            return;
        }
        self.unknown_path = false;
        state.search_path = if default {
            default_path()
        } else {
            schemas.to_vec()
        };
    }
    fn prepare_assignment(&mut self, state: &SchemaState, local: bool) -> bool {
        if local {
            if !self.active {
                return false;
            }
            self.saved_search_path
                .get_or_insert_with(|| (state.search_path.clone(), self.unknown_path));
        } else {
            self.saved_search_path = None;
        }
        true
    }
}

pub(super) fn build_column(
    state: &SchemaState,
    schema: &str,
    table: &str,
    col: &SqlSchemaColumnDef,
    fallback: &SchemaProvenance,
) -> (SchemaColumn, Option<SchemaSequence>) {
    let col_prov = SchemaProvenance::new(fallback.file.clone(), col.line);
    let (default_expression, seq) = if col.is_serial && col.default_expression.is_none() {
        let seq_name =
            super::names::allocate_schema_name(state, schema, table, Some(&col.name), "seq");
        let visible = super::resolve::effective_search_path(state)
            .into_iter()
            .find(|candidate| {
                candidate == schema
                    || super::resolve::schema_name_taken(state, candidate, &seq_name)
            });
        let name = crate::idents::pg_quote_ident(&seq_name);
        let target = if visible.as_deref() == Some(schema) {
            name
        } else {
            format!("{}.{name}", crate::idents::pg_quote_ident(schema))
        }
        .replace('\'', "''");
        let sequence = SchemaSequence {
            comment: None,
            comment_provenance: None,
            schema: schema.to_string(),
            name: seq_name,
            owned_by: Some((schema.to_string(), table.to_string(), col.name.clone())),
            provenance: col_prov.clone(),
        };
        (
            Some(format!("nextval('{target}'::regclass)")),
            Some(sequence),
        )
    } else {
        (
            col.default_expression.as_ref().map(ToString::to_string),
            None,
        )
    };
    (
        SchemaColumn {
            name: col.name.clone(),
            data_type: col.data_type.clone(),
            enum_type: col
                .type_name
                .as_ref()
                .and_then(|name| super::auxiliary::enum_key(state, name)),
            nullable: col.nullable,
            local_not_null: !col.nullable,
            not_null_no_inherit: col.not_null_no_inherit,
            default_expression,
            default_ast: col.default_expression.clone(),
            default_provenance: col.default_expression.as_ref().map(|_| col_prov.clone()),
            default_sequence: seq
                .as_ref()
                .map(|seq| (seq.schema.clone(), seq.name.clone())),
            generated: col.generated,
            generated_expression: col.generated_expression.as_ref().map(ToString::to_string),
            generated_ast: col.generated_expression.clone(),
            generated_provenance: col.generated_expression.as_ref().map(|_| col_prov.clone()),
            local: true,
            inheritance_count: 0,
            identity: col.identity,
            comment: None,
            comment_provenance: None,
            provenance: col_prov,
        },
        seq,
    )
}

pub(super) fn mutate_columns(
    state: &mut SchemaState,
    table: &crate::schema_state::SqlQualifiedName,
    name: &str,
    only: bool,
    mut apply: impl FnMut(&mut SchemaColumn),
) {
    let Some(key) = super::resolve::relation_key(state, table) else {
        return;
    };
    let targets = if only {
        vec![key]
    } else {
        super::resolve::descendant_closure(state, key, true)
    };
    for key in targets {
        if let Some(column) = state
            .relations
            .get_mut(&key)
            .and_then(|rel| rel.columns.iter_mut().find(|column| column.name == name))
        {
            apply(column);
        }
    }
}

pub(super) fn add_identity(
    state: &mut SchemaState,
    table: &crate::schema_state::SqlQualifiedName,
    column: &str,
    identity: crate::schema_state::SchemaIdentityKind,
) {
    let Some(root) = super::resolve::relation_key(state, table) else {
        return;
    };
    for key in super::resolve::descendant_closure(state, root.clone(), false) {
        if let Some(column) = state.relations.get_mut(&key).and_then(|relation| {
            relation
                .columns
                .iter_mut()
                .find(|candidate| candidate.name == column)
        }) {
            column.identity = Some(identity);
            column.nullable = false;
            column.local_not_null |= key == root;
        }
    }
}
