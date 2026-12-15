use super::{LiveTable, SqlTableSchemaEvent, TableChanges};
use std::collections::BTreeSet;

impl<'a> TableChanges<'a> {
    pub(in super::super) fn restore(&self, table: &mut LiveTable<'a>) -> bool {
        if self.renames.is_empty() {
            return self.restore_segment(table);
        }
        // The two sides of a rename may use the same spelling for different
        // columns. Undo later additions before restoring the earlier name.
        let skipped = self.skipped_additions();
        let mut remaining = self.events.as_slice();
        for &(at, old, new) in self.renames.iter().rev() {
            let split = remaining.partition_point(|(ordinal, _)| *ordinal < at);
            let mut later = Self::default();
            for &(ordinal, event) in &remaining[split..] {
                if !skipped.contains(&ordinal) {
                    later.push(ordinal, event);
                }
            }
            if !later.restore_segment(table) {
                return false;
            }
            if table.columns.iter().any(|column| column.name == new) {
                table.columns.retain(|column| column.name != old);
                super::super::super::super::live::rename::rename(table, new, old);
            }
            remaining = &remaining[..split];
        }
        let mut earlier = Self {
            suffix: self.suffix.clone(),
            ..Self::default()
        };
        for name in earlier.suffix.required() {
            earlier.added.insert(name, super::Addition::Appended);
        }
        for &(ordinal, event) in remaining {
            earlier.push(ordinal, event);
        }
        earlier.restore_segment(table)
    }

    // A successful rename proves the destination exists. Unrelated renames
    // do not end that proof, but a cascade may remove an indirect dependent.
    fn skipped_additions(&self) -> BTreeSet<usize> {
        let mut present = BTreeSet::new();
        let mut skipped = BTreeSet::new();
        let mut renames = self.renames.iter().copied().peekable();
        for &(ordinal, event) in &self.events {
            while let Some((_, old, new)) = renames.next_if(|(at, _, _)| *at <= ordinal) {
                present.remove(old);
                present.insert(new);
            }
            match event {
                SqlTableSchemaEvent::AddColumn {
                    column,
                    if_not_exists: true,
                    ..
                } if present.contains(column.name.as_str()) => {
                    skipped.insert(ordinal);
                }
                SqlTableSchemaEvent::DropColumn { cascade: true, .. } => present.clear(),
                SqlTableSchemaEvent::DropColumn { columns, .. } => {
                    for name in columns {
                        present.remove(name.as_str());
                    }
                }
                _ => {}
            }
        }
        skipped
    }
}
