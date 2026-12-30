use super::{Fields, HashMap, HashSet, SymbolId};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// A selection is built from right to left as writes flow back through
/// aliases. Share the tail instead of copying every key on every edge.
type Tail = Option<usize>;

struct Node {
    key: Option<usize>,
    tail: Tail,
    len: usize,
}

#[derive(Default)]
pub(super) struct Selections {
    nodes: Vec<Node>,
    // Branching aliases can reuse a property across thousands of different tails.
    // Store its text once, independent of the number of paths.
    names: Vec<Arc<str>>,
    keys: FxHashMap<Arc<str>, usize>,
    ids: FxHashMap<(Option<usize>, Tail), usize>,
    writes: FxHashMap<SymbolId, Vec<usize>>,
}

impl Selections {
    fn len(&self, tail: Tail) -> usize {
        tail.map_or(0, |id| self.nodes[id].len)
    }

    fn intern(&mut self, name: &str) -> usize {
        if let Some(&id) = self.keys.get(name) {
            return id;
        }
        let id = self.names.len();
        let name = Arc::<str>::from(name);
        self.names.push(Arc::clone(&name));
        self.keys.insert(name, id);
        id
    }

    fn prepend(&mut self, prefix: &[Option<String>], mut tail: Tail) -> Tail {
        for key in prefix.iter().rev() {
            let key = key.as_deref().map(|name| self.intern(name));
            let len = self.len(tail) + 1;
            tail = Some(*self.ids.entry((key, tail)).or_insert_with(|| {
                let id = self.nodes.len();
                self.nodes.push(Node { key, tail, len });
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
                    && nodes.zip(keys).all(|(node, key)| {
                        node.key
                            .zip(key.as_ref())
                            .is_none_or(|(id, name)| self.names[id].as_ref() == name)
                    })
            })
        })
    }
}

// A symbol may be reached with thousands of tails. Its outgoing edges
// stay the same throughout propagation.
struct Reached<'a> {
    paths: FxHashSet<Tail>,
    aliases: &'a [SymbolId],
    selections: &'a [(super::Path, SymbolId)],
    offset: Option<usize>,
    writes: Vec<usize>,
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
        let mut seen = FxHashMap::default();
        while let Some((mut path, id)) = pending.pop() {
            let reached = seen.entry(id).or_insert_with(|| Reached {
                paths: FxHashSet::default(),
                aliases: aliases.get(&id).map(Vec::as_slice).unwrap_or_default(),
                selections: self.paths.get(&id).map(Vec::as_slice).unwrap_or_default(),
                offset: self.offsets.get(&id).copied(),
                writes: Vec::new(),
            });
            let paths = &mut reached.paths;
            if paths.len() >= 4096 {
                written.insert(id);
                continue;
            }
            if !paths.insert(path) {
                continue;
            }
            if let Some(head) = path {
                let node = &selections.nodes[head];
                if let (Some(offset), Some(key)) = (reached.offset, node.key) {
                    let Some(index) = selections.names[key]
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_add(offset))
                    else {
                        continue;
                    };
                    path = selections.prepend(&[Some(index.to_string())], node.tail);
                }
            }
            if let Some(head) = path {
                reached.writes.push(head);
            }
            pending.extend(reached.aliases.iter().map(|parent| (path, *parent)));
            if path.is_none() && self.rest.contains(&id) {
                continue;
            }
            for (prefix, parent) in reached.selections {
                if prefix.len() + selections.len(path) <= 32 {
                    pending.push((selections.prepend(prefix, path), *parent));
                }
            }
        }
        for (id, reached) in seen {
            if !reached.writes.is_empty() {
                selections.writes.insert(id, reached.writes);
            }
        }
        selections
    }
}

#[cfg(test)]
mod tests;
