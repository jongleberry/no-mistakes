use crate::schema_state::events::SqlSchemaColumnDef;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::objects::{SchemaColumn, SchemaSequence};
use crate::schema_state::SchemaState;
use std::collections::BTreeSet;

mod context;
pub(super) use context::ReplayContext;
mod tx;
pub(super) use tx::{sync_do_scope, TxState};

pub(super) fn build_column(
    state: &SchemaState,
    views: &BTreeSet<(String, String)>,
    schema: &str,
    table: &str,
    col: &SqlSchemaColumnDef,
    fallback: &SchemaProvenance,
) -> (SchemaColumn, Option<SchemaSequence>) {
    let col_prov = SchemaProvenance::new(fallback.file.clone(), col.line);
    let (default_expression, seq) = if col.is_serial && col.default_expression.is_none() {
        let seq_name = super::names::allocate_schema_name(
            state,
            Some(views),
            schema,
            table,
            Some(&col.name),
            "seq",
        );
        let visible = super::resolve::effective_search_path(state)
            .into_iter()
            .find(|candidate| {
                candidate == schema
                    || super::resolve::schema_name_taken(state, Some(views), candidate, &seq_name)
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
