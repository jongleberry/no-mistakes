use super::super::derived::{is_primitive_field, Vals};
use super::{FxHashMap, FxHashSet, Uses};

#[derive(Clone)]
pub(super) struct Element {
    pub(super) name: String,
    pub(super) start: u32,
    pub(super) end: u32,
    pub(super) array: String,
    pub(super) field: Option<String>,
}

fn safe_tagged_read(
    tagged_reads: &FxHashMap<u32, Option<String>>,
    pos: u32,
    elem: &Element,
    speculative: &Vals,
) -> bool {
    match (&elem.field, tagged_reads.get(&pos)) {
        (Some(field), Some(None)) | (None, Some(Some(field))) => {
            is_primitive_field(speculative, &elem.array, field)
        }
        _ => false,
    }
}

impl Uses {
    pub(crate) fn finish(
        mut self,
        domains: &mut super::super::Domains,
        spreads: Vec<(String, String)>,
        speculative: &Vals,
        exports: &mut FxHashMap<String, u32>,
    ) -> FxHashSet<String> {
        self.settle_arguments(domains);
        self.mapped.finish(&mut domains.mapped_until);
        for projections in self.indexed.values() {
            for &(decl, _, _, _, extra) in projections {
                if extra == 0 {
                    domains.stable_locals.insert(decl);
                }
            }
        }
        for elem in self.elements {
            if self.references.get(&elem.name).is_some_and(|refs| {
                refs.range(elem.start..elem.end)
                    .any(|pos| !safe_tagged_read(&self.tagged_reads, *pos, &elem, speculative))
            }) {
                self.unsafe_names.insert(elem.array);
            }
        }
        for (name, id, start, end) in self.locals {
            if !self.references.get(&name).is_some_and(|refs| {
                refs.range(start..end)
                    .any(|pos| !matches!(self.tagged_reads.get(pos), Some(Some(_))))
            }) {
                domains.stable_locals.insert(id);
            }
        }
        for (copy, start) in self.callbacks.reads() {
            if let Some(refs) = self.references.get_mut(copy) {
                refs.remove(&start);
            }
        }
        for (name, id, start, end) in self.copies {
            if !self
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                domains.stable_locals.insert(id);
            }
        }
        // Spreading copies references. A write through any copy invalidates
        // the shared rows in its sources, including transitive spreads.
        for (copy, source) in spreads.iter().rev() {
            expose(exports, copy, source);
            if self.unsafe_names.contains(copy) {
                self.unsafe_names.insert(source.clone());
            }
        }
        for (copy, source) in spreads {
            expose(exports, &source, &copy);
        }
        domains.exported.extend(exports.keys().cloned());
        domains.guards = self.guards;
        self.unsafe_names
    }
}

// A shallow copy exposes its source rows only once the export exists.
// Keep the earliest exposure when several exports share the same rows.
fn expose(exports: &mut FxHashMap<String, u32>, from: &str, to: &str) {
    if let Some(&end) = exports.get(from) {
        exports
            .entry(to.to_owned())
            .and_modify(|at| *at = (*at).min(end))
            .or_insert(end);
    }
}
