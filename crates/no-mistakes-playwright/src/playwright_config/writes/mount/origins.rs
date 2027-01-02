use super::super::{Mutation, SymbolId, Target, Writes};
use std::collections::{BTreeMap, BTreeSet};

/// Destructuring copies a property value, but the selected object still
/// shares its identity with the source. Keep symbol IDs across local scopes.
#[derive(Clone, Default)]
pub(super) struct Origins {
    paths: BTreeMap<SymbolId, Vec<Vec<Option<String>>>>,
    aliases: BTreeMap<SymbolId, Vec<Target>>,
}

impl Origins {
    pub(super) fn has_writes(&self) -> bool {
        !self.paths.is_empty()
    }

    pub(super) fn has_writes_for(&self, symbol: SymbolId) -> bool {
        self.paths
            .get(&symbol)
            .is_some_and(|paths| !paths.is_empty())
    }

    pub(super) fn record(&mut self, target: &Target) {
        self.paths
            .entry(target.symbol)
            .or_default()
            .push(target.path.clone());
    }

    pub(super) fn first_index(&self, symbol: SymbolId, prefix: &[Option<String>]) -> Option<usize> {
        self.paths
            .get(&symbol)?
            .iter()
            .filter(|path| {
                path.iter()
                    .zip(prefix)
                    .all(|(a, b)| a.is_none() || b.is_none() || a == b)
            })
            .filter_map(
                |path| match path.get(prefix.len()).and_then(|key| key.as_deref()) {
                    Some("length") | None => Some(0),
                    Some(index) => index.parse().ok(),
                },
            )
            .min()
    }

    pub(super) fn changed(
        &self,
        symbol: SymbolId,
        keys: &[Option<String>],
        tracked_keys: &[&str],
    ) -> bool {
        if self.paths.is_empty() {
            return false;
        }
        tracked_keys.iter().any(|tracked| {
            let path = keys
                .iter()
                .rev()
                .cloned()
                .chain([Some((*tracked).into())])
                .collect();
            let mut pending = vec![Target::direct(symbol, path)];
            let mut seen = BTreeSet::new();
            while let Some(target) = pending.pop() {
                if !seen.insert((target.symbol, target.path.clone())) {
                    continue;
                }
                if target.path.len() > 16 || seen.len() > 4096 {
                    return true;
                }
                if self.paths.get(&target.symbol).is_some_and(|paths| {
                    paths.iter().any(|path| {
                        path.iter()
                            .zip(&target.path)
                            .all(|(a, b)| a.is_none() || b.is_none() || a == b)
                    })
                }) {
                    return true;
                }
                for alias in self.aliases.get(&target.symbol).into_iter().flatten() {
                    pending.extend(alias.apply(&target.path, Mutation::Write));
                }
            }
            false
        })
    }
}

impl Writes<'_, '_> {
    pub(in super::super) fn project_mount_writes(&mut self) {
        if let Some(mount) = self.next_mount.as_deref_mut() {
            if !mount.origins.paths.is_empty() {
                mount.origins.aliases = std::mem::take(&mut self.aliases);
            }
        }
    }
}
