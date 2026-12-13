use super::{Category, SnapshotTable};

pub(super) fn fill(target: &mut SnapshotTable, observed: &SnapshotTable, category: Category) {
    match category {
        Category::Columns => target.columns.clone_from(&observed.columns),
        Category::Constraints => {
            target.primary_key.clone_from(&observed.primary_key);
            target.foreign_keys.clone_from(&observed.foreign_keys);
            target
                .check_constraints
                .clone_from(&observed.check_constraints);
            target
                .unique_constraints
                .clone_from(&observed.unique_constraints);
        }
        Category::Indexes => target.indexes.clone_from(&observed.indexes),
        Category::Triggers => target.triggers.clone_from(&observed.triggers),
        Category::Partitions => {
            target.partition_of.clone_from(&observed.partition_of);
            target.inherited_from.clone_from(&observed.inherited_from);
            target.has_descendants = observed.has_descendants;
            target.omitted_partition_leaves = observed.omitted_partition_leaves;
            target
                .physical_partition
                .clone_from(&observed.physical_partition);
        }
        Category::TableComments => target.comment.clone_from(&observed.comment),
        Category::ColumnComments => {
            if let (Some(columns), Some(rows)) = (&mut target.columns, &observed.columns) {
                for (name, column) in columns {
                    if let Some(row) = rows.get(name) {
                        column.comment.clone_from(&row.comment);
                    }
                }
            }
        }
        Category::Rls => {}
    }
}
