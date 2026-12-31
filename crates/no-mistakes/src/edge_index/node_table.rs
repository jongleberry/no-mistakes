use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

const EMPTY: u32 = u32::MAX;

/// Open-addressed hash table mapping `Node` keys to indices in `EdgeIndex::nodes`
/// without storing a second copy of the `Node` values.
#[derive(Debug, Clone, Default)]
pub(crate) struct NodeIdTable {
    slots: Vec<u32>,
    len: usize,
}

impl NodeIdTable {
    pub(crate) fn with_capacity(expected: usize) -> Self {
        if expected == 0 {
            return Self::default();
        }
        let cap = table_capacity(expected);
        Self {
            slots: vec![EMPTY; cap],
            len: 0,
        }
    }

    pub(crate) fn get<Node: Eq + Hash>(&self, nodes: &[Node], key: &Node) -> Option<u32> {
        if self.slots.is_empty() {
            return None;
        }
        let mask = self.slots.len() - 1;
        let mut idx = hash_node(key) & mask;
        loop {
            let slot = self.slots[idx];
            if slot == EMPTY {
                return None;
            }
            if &nodes[slot as usize] == key {
                return Some(slot);
            }
            idx = (idx + 1) & mask;
        }
    }

    pub(crate) fn insert<Node: Eq + Hash>(&mut self, nodes: &[Node], id: u32) {
        debug_assert_ne!(id, EMPTY, "edge index node count exceeds u32::MAX - 1");
        if self.slots.is_empty() || (self.len + 1) * 10 > self.slots.len() * 7 {
            let new_cap = if self.slots.is_empty() {
                8
            } else {
                self.slots
                    .len()
                    .checked_mul(2)
                    .expect("node table overflow")
            };
            self.rehash(nodes, new_cap);
        }
        let mask = self.slots.len() - 1;
        let mut idx = hash_node(&nodes[id as usize]) & mask;
        while self.slots[idx] != EMPTY {
            debug_assert_ne!(self.slots[idx], id);
            idx = (idx + 1) & mask;
        }
        self.slots[idx] = id;
        self.len += 1;
    }

    fn rehash<Node: Eq + Hash>(&mut self, nodes: &[Node], new_cap: usize) {
        let mut next = vec![EMPTY; new_cap];
        let mask = new_cap - 1;
        for &slot in &self.slots {
            if slot == EMPTY {
                continue;
            }
            let mut idx = hash_node(&nodes[slot as usize]) & mask;
            while next[idx] != EMPTY {
                idx = (idx + 1) & mask;
            }
            next[idx] = slot;
        }
        self.slots = next;
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    #[cfg(test)]
    pub(crate) fn slots_len(&self) -> usize {
        self.slots.len()
    }
}

fn table_capacity(expected: usize) -> usize {
    let raw = expected.saturating_mul(10) / 7 + 1;
    raw.next_power_of_two().max(8)
}

fn hash_node<Node: Hash + ?Sized>(node: &Node) -> usize {
    let mut hasher = FxHasher::default();
    node.hash(&mut hasher);
    hasher.finish() as usize
}
