//! Coarse reachability only for selections whose exact projection failed.
use super::{Binding, Field, FragmentBindings};
use crate::fx::FxHashMap;

impl Binding {
    pub(super) fn root(&self) -> &Binding {
        let mut root = self;
        while let Binding::Property(parent, _) = root {
            root = parent;
        }
        root
    }
}

impl FragmentBindings {
    pub(in crate::embedded::tags::fragments) fn index_evidence(
        &mut self,
        links: Vec<(Binding, Binding)>,
    ) {
        let mut edges: FxHashMap<_, Vec<_>> = FxHashMap::default();
        let mut connect = |from: &Binding, to: &Binding| {
            edges
                .entry(from.root().clone())
                .or_default()
                .push(to.root().clone());
        };
        for (source, target) in links {
            connect(&source, &target);
        }
        for (target, sources) in &self.aliases {
            for source in sources {
                connect(&source.1, &target.1);
            }
        }
        for (target, fields) in &self.objects {
            for field in fields {
                if let Field::Spread(Some(source)) = field {
                    connect(&source.1, &target.1);
                }
            }
        }
        let mut pending: Vec<_> = self.keys.iter().map(|key| key.1.root().clone()).collect();
        pending.extend(self.imported.iter().cloned());
        while let Some(binding) = pending.pop() {
            if self.related.insert(binding.clone()) {
                if let Some(next) = edges.remove(&binding) {
                    pending.extend(next);
                }
            }
        }
    }
}
