use crate::schema_state::events::SqlSchemaColumnDef;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::objects::{SchemaColumn, SchemaSequence};
use crate::schema_state::SchemaState;

#[derive(Default)]
pub(super) struct TxState {
    active: bool,
    saved_search_path: Option<Vec<String>>,
}

impl TxState {
    pub(super) fn begin(&mut self) {
        self.active = true;
    }

    pub(super) fn commit(&mut self, state: &mut SchemaState, chain: bool) {
        if let Some(saved) = self.saved_search_path.take() {
            state.search_path = saved;
        }
        self.active = chain;
    }

    pub(super) fn set_search_path(
        &mut self,
        state: &mut SchemaState,
        schemas: &[String],
        default: bool,
        local: bool,
        default_path: fn() -> Vec<String>,
    ) {
        if local {
            if !self.active {
                return;
            }
            self.saved_search_path
                .get_or_insert_with(|| state.search_path.clone());
        } else {
            self.saved_search_path = None;
        }
        state.search_path = if default {
            default_path()
        } else {
            schemas.to_vec()
        };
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
        let seq_name = super::resolve::allocate_schema_name(
            state,
            schema,
            &format!("{table}_{}_seq", col.name),
        );
        let target = if schema == "public" {
            seq_name.clone()
        } else {
            format!("{schema}.{seq_name}")
        };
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
