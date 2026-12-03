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
        (col.default_expression.clone(), None)
    };
    (
        SchemaColumn {
            name: col.name.clone(),
            data_type: col.data_type.clone(),
            nullable: col.nullable,
            default_expression,
            generated: col.generated,
            generated_expression: col.generated_expression.clone(),
            identity: col.identity,
            comment: None,
            comment_provenance: None,
            provenance: col_prov,
        },
        seq,
    )
}
