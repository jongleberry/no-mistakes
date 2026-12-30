//! Parameter proofs look up just a few callable IDs. Share the positions that
//! can supply each ID, never the group-specific winner.
use super::{trace, Active, FxHashMap, NodeId, Path, PathBuf, ResolvedCallSite};
use no_mistakes_core::codebase::dependencies::graph::TestRuntimeCalls;

type Key<'a> = (&'a Path, u32);
type Added<'a> = FxHashMap<Key<'a>, (usize, &'a NodeId)>;
pub(super) type Positions = FxHashMap<PathBuf, FxHashMap<u32, Vec<usize>>>;

fn key(node: &NodeId) -> Option<Key<'_>> {
    match node {
        NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } => Some((file.as_ref(), id.0)),
        _ => None,
    }
}

fn record(table: &mut Positions, node: &NodeId, i: usize, source: bool) {
    let Some((file, id)) = key(node) else { return };
    let ids = match table.get_mut(file) {
        Some(ids) => ids,
        None => table.entry(file.to_owned()).or_default(),
    };
    let indices = ids.entry(id).or_insert_with(|| Vec::with_capacity(1));
    if source {
        // The original source is always recorded, even at a suppressed
        // call. No earlier record can win this ID.
        indices.clear();
    }
    if indices.last() != Some(&i) {
        indices.push(i);
    }
}

impl Active<'_> {
    pub(super) fn owner_positions(&self, sites: &[ResolvedCallSite]) -> &Positions {
        self.index.owners.get_or_init(|| {
            trace("test-no-live-repository-scan.owner-positions", || {
                let mut table = Positions::default();
                for (i, site) in sites.iter().enumerate() {
                    record(&mut table, self.node(i), i, true);
                    for target in site.target_nodes() {
                        record(&mut table, target, i, false);
                    }
                }
                table
            })
        })
    }
}

pub(in super::super) struct Changes<'g>(Added<'g>);

impl<'g> Changes<'g> {
    pub(in super::super) fn new() -> Self {
        Self(Added::default())
    }

    pub(in super::super) fn record(&mut self, i: usize, target: &'g NodeId) {
        if let Some(key) = key(target) {
            self.0.insert(key, (i, target));
        }
    }

    fn winner<'a>(
        &'a self,
        table: &Positions,
        wanted: Key<'_>,
        mut current: impl FnMut(usize) -> Option<&'a NodeId>,
    ) -> Option<&'a NodeId> {
        let added = self.0.get(&wanted);
        // Each position records its original source first, then all effective
        // targets in order. A replacement can introduce an entirely new ID.
        if let Some(positions) = table.get(wanted.0).and_then(|ids| ids.get(&wanted.1)) {
            for &i in positions.iter().rev() {
                if added.is_some_and(|&(at, _)| at >= i) {
                    break;
                }
                if let Some(node) = current(i) {
                    return Some(node);
                }
            }
        }
        added.map(|&(_, node)| node)
    }
}

pub(in super::super) enum Nodes<'g> {
    Projected {
        active: &'g Active<'g>,
        sites: &'g [ResolvedCallSite],
        calls: &'g TestRuntimeCalls,
        changes: Changes<'g>,
    },
    #[cfg(test)]
    Fixed(FxHashMap<PathBuf, FxHashMap<u32, NodeId>>),
}

impl Nodes<'_> {
    pub(in super::super) fn get(&self, file: &Path, id: u32) -> Option<&NodeId> {
        match self {
            Self::Projected {
                active,
                sites,
                calls,
                changes,
            } => {
                let wanted = (file, id);
                changes.winner(active.owner_positions(sites), wanted, |i| {
                    let effective = calls.callers(i, &sites[i]).map(|(target, _)| target);
                    std::iter::once(active.node(i))
                        .chain(effective)
                        .filter(|node| key(node) == Some(wanted))
                        .last()
                })
            }
            #[cfg(test)]
            Self::Fixed(map) => map.get(file)?.get(&id),
        }
    }
}

#[cfg(test)]
mod tests;
