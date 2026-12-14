use super::{pg_quote_ident, Category, Comparison, SchemaRelation, SnapshotTable};

/// The complete catalog supplies missing inventory to both the SQL projection
/// and the shape adapter. Reconcile comments before either consumes those rows.
pub(super) fn restore(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    context: &mut Comparison<'_>,
) {
    let Some(rows) = baseline.columns.as_mut() else {
        return;
    };
    for column in &relation.columns {
        let Some(row) = rows.get_mut(&column.name) else {
            continue;
        };
        let authored = column.authored_comment_at();
        if column.comment_uncertain.is_some()
            || (authored.is_none()
                && (!relation.coverage.column_comments.is_proven()
                    || column.type_uncertainty.is_some()))
        {
            continue;
        }
        context.record(
            ("column", Some(&pg_quote_ident(&column.name))),
            Some(Category::Columns),
            authored.unwrap_or(&column.provenance),
            "comment",
            &column.comment,
            &row.comment,
        );
        row.comment.clone_from(&column.comment);
    }
}
