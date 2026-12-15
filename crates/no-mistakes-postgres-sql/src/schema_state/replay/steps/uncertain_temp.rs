use super::affected_categories;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEventKind as Kind};
use crate::schema_state::model::{SchemaCoverageCategory as Cat, SchemaProvenance};
use crate::schema_state::{OpaqueSchemaStatement, SchemaState, SqlSchemaAuxiliaryEvent as Aux};

pub(in crate::schema_state::replay) fn invalidate_uncertain_temp_shadow(
    state: &mut SchemaState,
    ctx: &mut super::super::columns::ReplayContext,
    kind: &Kind,
    tx_active: bool,
    provenance: &SchemaProvenance,
) {
    if let Some(name) = cleared_temp_name(kind, tx_active) {
        ctx.uncertain_temp_names.remove(name);
    }
    if let Some(bare) = unqualified_target_name(kind) {
        if ctx.uncertain_temp_names.contains(bare)
            && state
                .relations
                .contains_key(&("pg_temp".to_string(), bare.to_string()))
        {
            let path = super::super::resolve::effective_search_path(state);
            let pg_pos = path.iter().position(|s| s == "pg_temp");
            let perm = path.iter().enumerate().find(|(_, s)| {
                s.as_str() != "pg_temp"
                    && state
                        .relations
                        .contains_key(&((*s).clone(), bare.to_string()))
            });
            if let (Some(pg_idx), Some((perm_idx, perm_schema))) = (pg_pos, perm) {
                if pg_idx < perm_idx && !is_noop_add_column(state, perm_schema, bare, kind) {
                    let target = SqlQualifiedName {
                        schema: Some(perm_schema.clone()),
                        name: bare.to_string(),
                    };
                    super::super::resolve::apply_opaque(
                        state,
                        Some(&target),
                        &affected_categories(kind),
                        "unqualified statement target may resolve to permanent relation after conditional DISCARD TEMP",
                        provenance,
                    );
                }
            }
        }
    }
    if let Kind::Auxiliary(aux) = kind {
        if let Aux::CreateView(view) = aux.as_ref() {
            if view_depends_on_uncertain_temp(state, ctx, view) {
                let schema =
                    super::super::resolve::creation_schema(state, view.name.schema.as_deref());
                state.record_opaque_statement(OpaqueSchemaStatement {
                    file: provenance.file.clone(),
                    line: provenance.line,
                    replay_step: provenance.replay_step,
                    query_catalog_only: false,
                    preserves_namespace: provenance.preserves_namespace,
                    reason: "view definition may depend on temporary relation removed by conditional DISCARD TEMP".to_string(),
                    target: Some((schema, view.name.name.clone())),
                    categories: Cat::ALL.to_vec(),
                    view_kind: None,
                });
            }
        }
    }
}

fn cleared_temp_name(kind: &Kind, tx_active: bool) -> Option<&str> {
    match kind {
        Kind::CreateTable(c)
            if (c.temporary || c.table.schema.as_deref() == Some("pg_temp"))
                && !c.conditional
                && c.catalog_guard.is_none()
                && (!c.on_commit_drop || tx_active) =>
        {
            Some(c.table.name.as_str())
        }
        Kind::DropTable {
            table,
            conditional: false,
            ..
        } if table.schema.as_deref() == Some("pg_temp") => Some(table.name.as_str()),
        Kind::Auxiliary(aux) => match aux.as_ref() {
            Aux::CreateView(v)
                if (v.temporary || v.name.schema.as_deref() == Some("pg_temp"))
                    && !v.conditional =>
            {
                Some(v.name.name.as_str())
            }
            Aux::DropView {
                name,
                conditional: false,
                ..
            } if name.schema.as_deref() == Some("pg_temp") => Some(name.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

pub(in crate::schema_state::replay) fn unqualified_target_name(kind: &Kind) -> Option<&str> {
    let target = match kind {
        Kind::AlterTable { table, .. }
        | Kind::AddColumn { table, .. }
        | Kind::AddConstraint { table, .. }
        | Kind::ValidateConstraint { table, .. }
        | Kind::SetColumnDefault { table, .. }
        | Kind::SetColumnNotNull { table, .. }
        | Kind::AddColumnIdentity { table, .. }
        | Kind::DropTable { table, .. }
        | Kind::CommentTable { table, .. }
        | Kind::CommentColumn { table, .. }
        | Kind::OpaqueAlter { table, .. } => Some(table),
        Kind::CreateIndex(index) => Some(&index.table),
        Kind::Opaque {
            table_presence: crate::schema_state::OpaqueTablePresence::None,
            target,
            ..
        } => target.as_ref(),
        Kind::Auxiliary(aux) => match aux.as_ref() {
            Aux::Relation { table, .. } => Some(table),
            Aux::DropView { name, .. }
            | Aux::RenameView { name, .. }
            | Aux::SetViewSchema { name, .. }
            | Aux::Comment { name, .. } => Some(name),
            _ => None,
        },
        _ => None,
    }?;
    target.schema.is_none().then_some(target.name.as_str())
}

fn is_noop_add_column(state: &SchemaState, schema: &str, table: &str, kind: &Kind) -> bool {
    let Kind::AddColumn {
        if_not_exists: true,
        column,
        ..
    } = kind
    else {
        return false;
    };
    state
        .relations
        .get(&(schema.to_string(), table.to_string()))
        .is_some_and(|rel| {
            rel.coverage.columns.is_proven()
                && rel
                    .columns
                    .iter()
                    .any(|existing| existing.name == column.name)
        })
}

fn view_depends_on_uncertain_temp(
    state: &SchemaState,
    ctx: &super::super::columns::ReplayContext,
    view: &crate::schema_state::SqlSchemaCreateView,
) -> bool {
    if view.conditional
        || view.materialized
        || view.temporary
        || view.name.schema.as_deref() == Some("pg_temp")
    {
        return false;
    }
    let mut binding_changes = false;
    for dep in &view.relations {
        if dep.schema.as_deref() == Some("pg_temp") {
            return false;
        }
        if dep.schema.is_some() {
            continue;
        }
        let without_temp = resolve_unqualified_without_uncertain_temp(state, ctx, &dep.name);
        if without_temp
            .as_ref()
            .is_some_and(|key| key.0 == "pg_temp" || state.relations[key].temporary)
        {
            return false;
        }
        if super::super::resolve::relation_key(state, dep) != without_temp {
            binding_changes = true;
        }
    }
    binding_changes
}

fn resolve_unqualified_without_uncertain_temp(
    state: &SchemaState,
    ctx: &super::super::columns::ReplayContext,
    name: &str,
) -> Option<(String, String)> {
    super::super::resolve::effective_search_path(state)
        .into_iter()
        .filter(|schema| !(schema == "pg_temp" && ctx.uncertain_temp_names.contains(name)))
        .map(|schema| (schema, name.to_string()))
        .find(|key| state.relations.contains_key(key))
}
