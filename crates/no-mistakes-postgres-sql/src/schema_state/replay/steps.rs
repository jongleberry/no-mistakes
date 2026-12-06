use crate::schema_state::SqlSchemaEvent;
use crate::types::SqlUnanalyzableStatement;

pub(super) enum Step<'a> {
    Event(&'a SqlSchemaEvent),
    Unanalyzable(&'a SqlUnanalyzableStatement),
}

impl<'a> Step<'a> {
    pub(super) fn sort_key(&self) -> (&'a [usize], usize, u8) {
        match self {
            Self::Event(e) => (e.source_order.as_slice(), e.line, 0),
            Self::Unanalyzable(u) => (u.source_order.as_slice(), u.line, 1),
        }
    }
}

pub(super) fn affected_categories(
    kind: &crate::schema_state::SqlSchemaEventKind,
) -> Vec<crate::schema_state::SchemaCoverageCategory> {
    use crate::schema_state::{SchemaCoverageCategory as Cat, SqlSchemaEventKind as Kind};
    match kind {
        Kind::CreateIndex(_) | Kind::OpaqueIndex { .. } => vec![Cat::Indexes],
        Kind::DropIndex { cascade, .. } => {
            if *cascade {
                vec![Cat::Indexes, Cat::Constraints]
            } else {
                vec![Cat::Indexes]
            }
        }
        Kind::SetColumnDefault { .. } | Kind::CommentColumn { .. } | Kind::CommentTable { .. } => {
            vec![Cat::Columns]
        }
        Kind::AddColumn { .. }
        | Kind::AddConstraint { .. }
        | Kind::AddColumnIdentity { .. }
        | Kind::SetColumnNotNull { .. } => vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
        Kind::ValidateConstraint { .. } => vec![Cat::Constraints],
        Kind::Opaque { categories, .. } => categories.clone(),
        Kind::OpaqueAlter {
            categories,
            partition: None,
            invalidate_incoming_foreign_keys: false,
            ..
        } => categories.clone(),
        _ => Cat::ALL.to_vec(),
    }
}

pub(super) fn default_search_path() -> Vec<String> {
    vec!["public".to_string()]
}

pub(super) fn init_state(
    ordered: &[(&str, &crate::types::SqlSchemaFileFacts)],
) -> crate::schema_state::SchemaState {
    crate::schema_state::SchemaState {
        migration_order: ordered
            .iter()
            .map(|(path, _)| (*path).to_string())
            .collect(),
        search_path: default_search_path(),
        relations: std::collections::BTreeMap::new(),
        sequences: std::collections::BTreeMap::new(),
        opaque_statements: Vec::new(),
    }
}

pub(super) fn discard_temporary(
    state: &mut crate::schema_state::SchemaState,
    ctx: &mut super::columns::ReplayContext,
) {
    state
        .relations
        .retain(|(schema, _), relation| !relation.temporary && schema != "pg_temp");
    state.sequences.retain(|(schema, _), _| schema != "pg_temp");
    ctx.views.retain(|(schema, _)| schema != "pg_temp");
}

pub(super) fn drop_table(
    state: &mut crate::schema_state::SchemaState,
    table: &crate::schema_state::SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    let Some(key) = super::resolve::relation_key(state, table) else {
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            super::resolve::apply_opaque(
                state,
                None,
                &crate::schema_state::SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
        }
        return;
    };
    let descendants = super::resolve::descendant_closure(state, key, cascade);
    remove_dropped_tables(state, descendants.dropped.clone());
    for (us, ut) in descendants.uncertain {
        let target = crate::schema_state::SqlQualifiedName {
            schema: Some(us),
            name: ut,
        };
        super::resolve::apply_opaque(
            state,
            Some(&target),
            &crate::schema_state::SchemaCoverageCategory::ALL,
            "DROP TABLE parent cannot prove survival of child with unknown partition status",
            provenance,
        );
    }
    if cascade {
        super::dependencies::invalidate_expression_dependencies(
            state,
            "DROP TABLE CASCADE may remove dependent expressions",
            provenance,
        );
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !descendants
                    .dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    }
}

pub(super) fn remove_dropped_tables(
    state: &mut crate::schema_state::SchemaState,
    dropped: Vec<(String, String)>,
) {
    for rel_key in &dropped {
        state.relations.remove(rel_key);
    }
    super::dependencies::remove_owned_sequences(state, &dropped);
}

pub(super) fn apply_view_event(
    state: &crate::schema_state::SchemaState,
    ctx: &mut super::columns::ReplayContext,
    kind: &crate::schema_state::SqlSchemaEventKind,
) {
    use crate::schema_state::SqlSchemaEventKind as Kind;
    match kind {
        Kind::CreateView { name, temporary } => {
            let schema = if *temporary {
                "pg_temp".to_string()
            } else {
                super::resolve::creation_schema(state, name.schema.as_deref())
            };
            ctx.views.insert((schema, name.name.clone()));
        }
        Kind::DropView { name } => {
            if let Some(key) = resolve_view_key(state, ctx, name) {
                ctx.views.remove(&key);
            }
        }
        Kind::AlterView {
            name,
            new_name,
            rename_only,
        } => {
            if let Some(old_key) = resolve_view_key(state, ctx, name) {
                ctx.views.remove(&old_key);
                let target_schema = if *rename_only {
                    old_key.0
                } else {
                    new_name.schema.clone().unwrap_or(old_key.0)
                };
                ctx.views.insert((target_schema, new_name.name.clone()));
            }
        }
        _ => {}
    }
}

fn resolve_view_key(
    state: &crate::schema_state::SchemaState,
    ctx: &super::columns::ReplayContext,
    name: &crate::schema_state::SqlQualifiedName,
) -> Option<(String, String)> {
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        return ctx.views.contains(&key).then_some(key);
    }
    super::resolve::effective_search_path(state)
        .into_iter()
        .map(|schema| (schema, name.name.clone()))
        .find(|key| ctx.views.contains(key))
}
