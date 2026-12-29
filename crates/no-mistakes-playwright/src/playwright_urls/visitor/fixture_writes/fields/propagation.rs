use super::{Fields, HashMap, HashSet, SymbolId};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};

/// A selection is built from right to left as writes flow back through
/// aliases. Share the tail instead of copying every key on every edge.
type Tail = Option<usize>;

struct Node {
    key: Option<String>,
    tail: Tail,
    len: usize,
}

#[derive(Default)]
pub(super) struct Selections {
    nodes: Vec<Node>,
    ids: HashMap<(Option<String>, Tail), usize>,
    writes: FxHashMap<SymbolId, Vec<usize>>,
}

impl Selections {
    fn len(&self, tail: Tail) -> usize {
        tail.map_or(0, |id| self.nodes[id].len)
    }

    fn prepend(&mut self, prefix: &[Option<String>], mut tail: Tail) -> Tail {
        for key in prefix.iter().rev() {
            let len = self.len(tail) + 1;
            tail = Some(*self.ids.entry((key.clone(), tail)).or_insert_with(|| {
                let id = self.nodes.len();
                self.nodes.push(Node {
                    key: key.clone(),
                    tail,
                    len,
                });
                id
            }));
        }
        tail
    }

    pub(super) fn matches(&self, symbol: SymbolId, keys: &[Option<String>]) -> bool {
        self.writes.get(&symbol).is_some_and(|paths| {
            paths.iter().any(|&id| {
                let nodes = std::iter::successors(Some(&self.nodes[id]), |node| {
                    node.tail.map(|next| &self.nodes[next])
                });
                self.nodes[id].len == keys.len()
                    && nodes
                        .zip(keys)
                        .all(|(node, key)| key.is_none() || node.key.is_none() || *key == node.key)
            })
        })
    }
}

impl Fields {
    pub(super) fn propagate(
        &mut self,
        aliases: &HashMap<SymbolId, Vec<SymbolId>>,
        written: &mut HashSet<SymbolId>,
    ) -> Selections {
        let mut selections = Selections::default();
        let mut pending: Vec<_> = written.iter().map(|id| (None, *id)).collect();
        for (id, paths) in self.writes.drain() {
            pending.extend(
                paths
                    .into_iter()
                    .map(|path| (selections.prepend(&path, None), id)),
            );
        }
        // Self-selections can double the number of paths at each depth.
        // Budget each symbol separately, counting paths before rest translation.
        let mut seen = FxHashMap::<_, FxHashSet<Tail>>::default();
        while let Some((mut path, id)) = pending.pop() {
            let paths = seen.entry(id).or_default();
            if paths.len() >= 4096 {
                written.insert(id);
                continue;
            }
            if !paths.insert(path) {
                continue;
            }
            if let Some(head) = path {
                let node = &selections.nodes[head];
                if let (Some(offset), Some(key)) = (self.offsets.get(&id), &node.key) {
                    let Some(index) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_add(*offset))
                    else {
                        continue;
                    };
                    path = selections.prepend(&[Some(index.to_string())], node.tail);
                }
            }
            if let Some(head) = path {
                selections.writes.entry(id).or_default().push(head);
            }
            if let Some(parents) = aliases.get(&id) {
                pending.extend(parents.iter().map(|parent| (path, *parent)));
            }
            if path.is_none() && self.rest.contains(&id) {
                continue;
            }
            if let Some(parents) = self.paths.get(&id) {
                for (prefix, parent) in parents {
                    if prefix.len() + selections.len(path) <= 32 {
                        pending.push((selections.prepend(prefix, path), *parent));
                    }
                }
            }
        }
        selections
    }
}

#[cfg(test)]
mod tests;
