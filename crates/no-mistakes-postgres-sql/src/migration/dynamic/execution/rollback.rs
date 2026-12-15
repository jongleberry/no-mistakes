use super::{super::DynamicSql, Scope};

/// Statement ranges protected by PL/pgSQL exception handlers.
pub(in crate::migration) struct RollbackableBlocks(Vec<(usize, usize)>);

impl RollbackableBlocks {
    pub(super) fn new(mut blocks: Vec<(usize, usize)>) -> Self {
        blocks.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (start, end) in blocks {
            if let Some((_, merged_end)) = merged.last_mut() {
                if start <= *merged_end {
                    *merged_end = (*merged_end).max(end);
                    continue;
                }
            }
            merged.push((start, end));
        }
        Self(merged)
    }

    pub(in crate::migration) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(in crate::migration) fn contains(&self, statement: usize) -> bool {
        self.contains_counted(statement, || {})
    }

    fn contains_counted(&self, statement: usize, mut visit: impl FnMut()) -> bool {
        let at = self.0.partition_point(|&(_, end)| {
            visit();
            end <= statement
        });
        self.0.get(at).is_some_and(|&(start, _)| start <= statement)
    }
}

pub(in crate::migration::dynamic) fn mark_rollbackable(sources: &mut [DynamicSql], scope: Scope) {
    let blocks = scope.rollbackable_blocks();
    if !blocks.is_empty() {
        for source in sources {
            source.rollbackable = source
                .source_order
                .last()
                .is_some_and(|ordinal| blocks.contains(*ordinal));
        }
    }
}

#[cfg(test)]
mod tests;
