use super::super::events::SqlSchemaEventKind as Kind;
use super::super::model::SchemaProvenance;
use super::super::SchemaState;
use super::{alter, apply_table, columns, indexes_sequences, resolve, scope};

pub(super) fn apply_object_event(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    kind: &Kind,
    provenance: &SchemaProvenance,
) {
    match kind {
        Kind::AlterTable {
            table,
            if_exists,
            only,
            mutation,
        } => {
            alter::apply(
                state, &ctx.views, table, *if_exists, *only, mutation, provenance,
            );
        }
        Kind::SetColumnDefault {
            table,
            column,
            only,
            default_expression,
        } => {
            columns::mutate_columns(state, table, column, *only, |column| {
                column.default_expression = default_expression.as_ref().map(ToString::to_string);
                column.default_ast.clone_from(default_expression);
                column.default_provenance = default_expression.as_ref().map(|_| provenance.clone());
                column.default_sequence = None;
            });
        }
        Kind::SetColumnNotNull {
            table,
            column,
            only,
            not_null,
        } => {
            columns::set_not_null(state, table, column, *only, *not_null);
        }
        Kind::AddColumnIdentity {
            table,
            column,
            identity,
        } => {
            columns::add_identity(state, table, column, *identity);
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
        Kind::RenameIndex(index) => alter::rename_index(state, &ctx.views, index, provenance),
        Kind::AttachIndex(index) => alter::partition::attach_index(state, index, provenance),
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
