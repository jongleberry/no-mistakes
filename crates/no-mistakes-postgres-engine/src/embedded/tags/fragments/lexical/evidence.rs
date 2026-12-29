//! Coarse reachability only for selections whose exact projection failed.
use super::{Binding, Field, FragmentBindings, Key};
use crate::fx::{FxHashMap, FxHashSet};

pub(in crate::embedded::tags::fragments) struct FieldWrites {
    pub(super) plain: bool,
    settled: bool,
}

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
        self.index_non_plain_subtrees();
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
        self.inputs.index(&edges, &self.keys, &self.written);
        let mut pending: Vec<_> = self.keys.iter().map(|key| key.1.root().clone()).collect();
        pending.extend(self.imported.iter().cloned());
        propagate(&edges, pending, &mut self.related);

        // A direct import is settled per field. Its receiver still carries
        // evidence to copies, destructured bindings and whole-object reads.
        // Other writes can reach an import via an alias or a choice.
        let roots = self.imported_fields.keys().map(Binding::root).chain(
            self.written
                .keys()
                .chain(&self.opaque)
                .map(|key| key.1.root())
                .filter(|root| self.related.contains(*root)),
        );
        propagate(&edges, roots.cloned().collect(), &mut self.written_related);
    }
}

fn propagate(
    edges: &FxHashMap<Binding, Vec<Binding>>,
    mut pending: Vec<Binding>,
    reached: &mut FxHashSet<Binding>,
) {
    while let Some(binding) = pending.pop() {
        if reached.insert(binding.clone()) {
            if let Some(next) = edges.get(&binding) {
                pending.extend(next.iter().cloned());
            }
        }
    }
}

impl FragmentBindings {
    // A spread owns its literal. Only a single direct alias preserves identity.
    pub(super) fn receiver(&self, mut key: Key) -> Option<Key> {
        for _ in 0..=self.aliases.len() {
            match self.aliases.get(&key).map(Vec::as_slice) {
                Some([source]) if !source.0 && !self.objects.contains_key(&key) => {
                    key = source.clone();
                }
                // Setter effects still belong to the binding when its value
                // can be one of several objects.
                _ => return Some(key),
            }
        }
        None // Alias cycle.
    }

    pub(in crate::embedded::tags::fragments) fn plain_source(
        &self,
        source: Option<&Binding>,
    ) -> bool {
        source
            .and_then(|source| self.sources.get(source))
            .is_some_and(|value| value.plain(self))
    }

    pub(super) fn note_write(&mut self, key: Key, field: String, source: Option<&Binding>) {
        // A conditional write can leave the initial field intact. The export
        // lookup only accepts receivers with a concrete object id.
        let plain = self.plain_source(source);
        let settled = matches!(key.1, Binding::Local(_) | Binding::Literal(_))
            && self.initially_plain(&key, &field)
            && (plain || source.is_some_and(|source| self.field_imports.contains_key(source)));
        self.written
            .entry(key)
            .or_default()
            .entry(field)
            .and_modify(|writes| {
                writes.plain &= plain;
                writes.settled &= settled;
            })
            .or_insert(FieldWrites { plain, settled });
    }

    fn initially_plain(&self, key: &Key, field: &str) -> bool {
        let Some(fields) = self.objects.get(key) else {
            return false;
        };
        for item in fields.iter().rev() {
            match item {
                Field::Named(name, plain) if name == field => return *plain,
                Field::Spread(_) => return false,
                _ => {}
            }
        }
        false
    }

    pub(super) fn unresolved(&self, key: &Key) -> bool {
        let root = key.1.root();
        if !self.related.contains(root) && !self.written_related.contains(root) {
            return false;
        }
        // A direct read can use field-specific proof. Copies and whole-object
        // reads keep the receiver evidence when projection fails.
        if let Binding::Property(owner, field) = &key.1 {
            let parent = (key.0, owner.as_ref().clone());
            if self.opaque.contains(&parent) {
                return true;
            }
            let Some(parent) = self.receiver(parent) else {
                return true;
            };
            // A binding alone cannot prove a scalar initializer.
            if !self.aliases.contains_key(&parent)
                && !self.opaque.contains(&parent)
                && self
                    .written
                    .get(&parent)
                    .and_then(|fields| fields.get(field))
                    .is_some_and(|writes| writes.settled)
            {
                return false;
            }
        }
        true
    }
}

impl crate::embedded::tags::SqlTagNames {
    pub(in crate::embedded) fn reads_written_fragment(
        &self,
        expr: &oxc_ast::ast::Expression<'_>,
    ) -> bool {
        let Some(read) = super::Read::of(expr) else {
            return false;
        };
        let root = self
            .fragments
            .binding(read.root.name.as_str(), read.root.span.start);
        self.fragments.written_related.contains(&root) && self.fragments.contains_rooted(&read)
    }
}
