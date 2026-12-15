use super::{LiveTable, TableChanges};

impl<'a> TableChanges<'a> {
    pub(in super::super) fn restore(&self, table: &mut LiveTable<'a>) -> bool {
        if self.renames.is_empty() {
            return self.restore_segment(table);
        }
        // The two sides of a rename may use the same spelling for different
        // columns. Undo later additions before restoring the earlier name.
        let mut remaining = self.events.as_slice();
        for &(at, old, new) in self.renames.iter().rev() {
            let split = remaining.partition_point(|(ordinal, _)| *ordinal < at);
            let mut later = Self::default();
            for &(ordinal, event) in &remaining[split..] {
                later.push(ordinal, event);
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
}
