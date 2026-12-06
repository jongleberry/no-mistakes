use super::super::events::SqlSchemaEventKind as Kind;
use super::super::model::SchemaProvenance;
use super::super::SchemaState;
use super::{apply_table, columns, indexes_sequences, resolve, scope};

pub(super) fn apply_object_event(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    kind: &Kind,
    provenance: &SchemaProvenance,
) {
    match kind {
        Kind::ValidateConstraint { table, name } => {
            if let Some(rel) = resolve::existing_mut(state, table) {
                if let Some(fk) = rel.foreign_keys.get_mut(name) {
                    fk.validated = true;
                }
                if let Some(check) = rel.check_constraints.get_mut(name) {
                    check.validated = true;
                }
            }
        }
        Kind::SetColumnDefault {
            table,
            column,
            default_expression,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.default_expression = default_expression.clone();
            }
        }
        Kind::SetColumnNotNull {
            table,
            column,
            not_null,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.nullable = !*not_null;
            }
        }
        Kind::AddColumnIdentity {
            table,
            column,
            identity,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.identity = Some(*identity);
                col.nullable = false;
            }
        }
        Kind::DropTable {
            table,
            if_exists,
            cascade,
        } => {
            if *cascade && !ctx.views.is_empty() {
                ctx.views_may_have_cascaded = true;
            }
            apply_table::drop_table(state, table, *if_exists, *cascade, provenance);
        }
        Kind::CreateView {
            name,
            temporary,
            if_not_exists,
        } => ctx.create_view(state, name, *temporary, *if_not_exists),
        Kind::DropView { name } => ctx.drop_view(state, name),
        Kind::AlterView {
            name,
            new_name,
            rename_only,
        } => ctx.alter_view(state, name, new_name, *rename_only),
        Kind::CreateIndex(i) => indexes_sequences::create_index(state, ctx, i, provenance),
        Kind::DropIndex {
            name,
            if_exists,
            cascade,
        } => indexes_sequences::drop_index(state, name, *if_exists, *cascade, provenance),
        Kind::CreateSequence {
            name,
            if_not_exists,
            temporary,
            owned_by,
        } => indexes_sequences::create_sequence(
            state,
            &ctx.views,
            name,
            *if_not_exists,
            *temporary,
            owned_by.as_ref().map(|opt| opt.as_deref()),
            provenance,
        ),
        Kind::AlterSequenceOwner { .. } | Kind::DropSequence { .. } => {
            indexes_sequences::ownership::apply(state, kind, provenance)
        }
        Kind::CommentTable { .. } | Kind::CommentColumn { .. } => {
            scope::apply_comment(state, kind, provenance.clone());
        }
        Kind::Opaque {
            target,
            categories,
            reason,
        } => resolve::apply_opaque(state, target.as_ref(), categories, reason, provenance),
        Kind::OpaqueIndex { name, reason } => {
            indexes_sequences::opaque_index(state, name, reason, provenance)
        }
        _ => {}
    }
}
