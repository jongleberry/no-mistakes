use super::Document;
use crate::fx::FxHashSet;

impl Document {
    pub(crate) fn field_pair_merged(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.field_pair_merged_in(id, name, false, 0, &mut FxHashSet::default())
    }

    pub(crate) fn last_field_pair_merged(&self, id: usize, name: &str) -> Option<(usize, usize)> {
        self.field_pair_merged_in(id, name, true, 0, &mut FxHashSet::default())
    }

    pub(super) fn field_pair_merged_in(
        &self,
        id: usize,
        name: &str,
        last: bool,
        depth: usize,
        misses: &mut FxHashSet<(usize, usize)>,
    ) -> Option<(usize, usize)> {
        if depth > 16 {
            return None;
        }
        self.nodes.get(id)?;
        let key = (self.resolved_id(id), depth);
        if misses.contains(&key) {
            return None;
        }
        let direct = if last {
            self.last_field_pair(id, name)
        } else {
            self.field_pair(id, name)
        };
        if direct.is_some() {
            return direct;
        }
        let merge = self
            .mapping(id)?
            .as_chunks::<2>()
            .0
            .iter()
            .find_map(|pair| self.resolved(pair[0]).merge_key.then_some(pair[1]));
        let inherited = merge.and_then(|merge| {
            if let Some(items) = self.sequence(merge) {
                items.iter().find_map(|&item| {
                    self.field_pair_merged_in(item, name, last, depth + 1, misses)
                })
            } else {
                self.field_pair_merged_in(merge, name, last, depth + 1, misses)
            }
        });
        if inherited.is_none() {
            misses.insert(key);
        }
        inherited
    }
}
