use super::{FxHashSet, QueryUses};
use crate::fx::FxHashMap;

impl QueryUses {
    pub(super) fn resolve_recursive_demand(&mut self) -> Vec<usize> {
        let definitions: FxHashMap<_, _> = self
            .definitions
            .iter()
            .enumerate()
            .map(|(index, cte)| (cte.name.clone(), index))
            .collect();
        let mut pending: Vec<_> = self
            .definitions
            .iter()
            .enumerate()
            .filter(|(_, cte)| cte.forced || self.names.contains(&cte.name))
            .map(|(index, _)| index)
            .collect();
        let mut visited = FxHashSet::default();
        while let Some(index) = pending.pop() {
            if !visited.insert(index) {
                continue;
            }
            for name in std::mem::take(&mut self.definitions[index].names) {
                if let Some(&dependency) = definitions.get(&name) {
                    pending.push(dependency);
                } else {
                    self.names.insert(name);
                }
            }
        }
        self.names.retain(|name| !definitions.contains_key(name));
        let mut reachable: Vec<_> = visited.into_iter().collect();
        reachable.sort_unstable_by(|left, right| right.cmp(left));
        reachable
    }
}
