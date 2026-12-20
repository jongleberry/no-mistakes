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
    ) -> FxHashSet<String> {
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
        // Spreading copies references. A write through any copy invalidates
        // the shared rows in its sources, including transitive spreads.
        for (copy, source) in spreads.iter().rev() {
            if domains.exported.contains(copy) {
                domains.exported.insert(source.clone());
            }
            if self.unsafe_names.contains(copy) {
                self.unsafe_names.insert(source.clone());
            }
        }
        for (copy, source) in spreads {
            if domains.exported.contains(&source) {
                domains.exported.insert(copy);
            }
        }
        domains.guards = self.guards;
        self.unsafe_names
    }
}
