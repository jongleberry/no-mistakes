mod nullability;
pub(super) use nullability::set_not_null;

use crate::schema_state::events::SqlSchemaColumnDef;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::objects::{SchemaColumn, SchemaSequence};
use crate::schema_state::SchemaState;

mod context;
mod types;
pub(super) use types::{bind_type, domain_casts, unresolved_type_search_path};
mod tx;
pub(super) use context::ReplayContext;
pub(super) use tx::TxState;

pub(in crate::schema_state::replay) fn sync_do_scope(
    active_do: &mut Option<usize>,
    order: &[usize],
    state: &mut SchemaState,
    ctx: &mut ReplayContext,
    tx: &mut TxState,
) -> bool {
    let step_do = (order.len() >= 2 && order[0] != usize::MAX).then(|| order[0]);
    if *active_do == step_do {
        return false;
    }
    if active_do.take().is_some() {
        tx.end_implicit_do(state, ctx);
    }
    if let Some(do_ordinal) = step_do {
        *active_do = Some(do_ordinal);
        tx.begin_implicit_do(state, ctx);
    }
    true
}

pub(super) fn build_column(
    state: &SchemaState,
    schema: &str,
    table: &str,
    col: &SqlSchemaColumnDef,
    fallback: &SchemaProvenance,
    unknown_path: bool,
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
            possible_owners: Vec::new(),
            name_uncertain: super::names::namespace_is_uncertain(state, schema),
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
    let binding = bind_type(state, col.type_name.as_ref());
    let catalog_array = binding.catalog_array(col.catalog_array.as_deref());
    (
        SchemaColumn {
            collation: col.collation.clone(),
            name: col.name.clone(),
            data_type: col.data_type.clone(),
            catalog_text: binding.catalog_text(state, &col.data_type),
            catalog_builtin: binding.is_catalog_builtin(
                state,
                col.type_name.as_ref(),
                &col.data_type,
            ),
            row_type: binding.row_type.clone(),
            catalog_array: catalog_array.map(str::to_owned),
            domain_type: binding.domain_name(&col.data_type),
            statement_step: state.type_lookup_step,
            last_binding_change: None,
            type_uncertainty: binding.uncertainty(&col_prov),
            enum_type: binding.enum_type,
            nullable: col.nullable,
            local_not_null: !col.nullable,
            not_null_no_inherit: col.not_null_no_inherit,
            not_null_name: col.not_null_name.clone(),
            default_expression,
            default_ast: col.default_expression.clone(),
            default_domain_casts: domain_casts(
                state,
                col.default_expression.as_deref(),
                unknown_path,
            ),
            default_provenance: col.default_expression.as_ref().map(|_| col_prov.clone()),
            default_sequence: seq
                .as_ref()
                .map(|seq| (seq.schema.clone(), seq.name.clone())),
            generated: col.generated,
            generated_expression: col.generated_expression.as_ref().map(ToString::to_string),
            generated_ast: col.generated_expression.clone(),
            generated_domain_casts: domain_casts(
                state,
                col.generated_expression.as_deref(),
                unknown_path,
            ),
            generated_provenance: col.generated_expression.as_ref().map(|_| col_prov.clone()),
            local: true,
            inheritance_count: 0,
            identity: col.identity,
            comment: None,
            comment_provenance: None,
            comment_removed_at: None,
            possibly_displaced: false,
            copied_from_gap: false,
            comment_uncertain: None,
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
