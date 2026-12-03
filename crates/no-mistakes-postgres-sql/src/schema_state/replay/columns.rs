use crate::schema_state::events::{SqlQualifiedName, SqlSchemaColumnDef};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance};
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
                .get_or_insert_with(|| (state.search_path.clone(), self.unknown_path));
        } else {
            self.saved_search_path = None;
        }
        self.unknown_path = false;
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

pub(super) fn invalidate_dropped_index_cascade(
    state: &mut SchemaState,
    dropped_owner: Option<(String, String)>,
    provenance: &SchemaProvenance,
) {
    let reason = "DROP INDEX CASCADE may drop dependent foreign keys";
    match dropped_owner {
        Some((owner_schema, owner_table)) => {
            let affected: Vec<_> = state
                .relations
                .iter()
                .filter(|(_, rel)| {
                    rel.foreign_keys.values().any(|fk| {
                        fk.referenced_schema == owner_schema && fk.referenced_table == owner_table
                    })
                })
                .map(|((s, t), _)| SqlQualifiedName {
                    schema: Some(s.clone()),
                    name: t.clone(),
                })
                .collect();
            for target in affected {
                super::resolve::apply_opaque(
                    state,
                    Some(&target),
                    &[SchemaCoverageCategory::Constraints],
                    reason,
                    provenance,
                );
            }
        }
        None => super::resolve::poison_all_defined(
            state,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        ),
    }
}
