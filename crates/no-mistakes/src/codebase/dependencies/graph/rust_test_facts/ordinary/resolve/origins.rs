//! Keep name-based candidates even when the graph cannot prove their identity.
use super::super::super::syntax::Parsed;
use super::{Found, Kind, Names, ScopedPath, Trace};
use crate::codebase::lang_frontends::{
    rust_members::items::{Items, Origin, Written},
    LangFactMap,
};
use crate::fx::FxHashMap;
use std::path::Path;

#[derive(Default)]
pub(super) struct Origins {
    #[cfg(test)]
    traces: usize,
    definitions: Vec<Option<Origin>>,
    uses: Vec<Option<Origin>>,
}

impl Origins {
    pub(super) fn apply(self, items: &mut Items) {
        #[cfg(test)]
        {
            items.origin_traces = self.traces;
        }
        for (def, origin) in items.definitions.iter_mut().zip(self.definitions) {
            def.origin = origin;
        }
        for (usage, origin) in items.uses.iter_mut().zip(self.uses) {
            usage.origin = origin;
        }
    }
}

pub(super) fn collect<'a>(
    names: &Names<'a>,
    file: &'a Path,
    parsed: &Parsed,
    facts: &LangFactMap,
) -> Origins {
    let Some(members) = facts.rust_members.get(file) else {
        return Origins::default();
    };
    let mounts = &names.mounts[file];
    let blocks: FxHashMap<_, _> = parsed
        .blocks
        .iter()
        .enumerate()
        .map(|(index, b)| (b.start, index))
        .collect();
    let module = |written: &Written| {
        let [node] = mounts.get(&written.scope)?.as_slice() else {
            return None;
        };
        Some(*node)
    };
    #[cfg(test)]
    let traces = std::cell::Cell::new(0);
    let resolve = |written: &Written| {
        let node = module(written)?;
        let path = ScopedPath {
            scope: written.scope.clone(),
            block: match written.block {
                Some(start) => Some(*blocks.get(&start)?),
                None => None,
            },
            segments: written.segments.clone(),
            absolute: written.absolute,
            import: Some(written.import),
            macro_call: false,
            use_line: None,
        };
        #[cfg(test)]
        traces.set(traces.get() + 1);
        let found = Trace::new(names).resolve(node, file, &path, Kind::Other)?;
        match found.as_slice() {
            [Found::Item(_, name, owner)] => Some((*owner, (*name).to_owned())),
            _ => None,
        }
    };
    let definitions = members
        .items
        .definitions
        .iter()
        .map(|d| {
            if d.written.segments.is_empty() {
                Some((
                    module(&d.written)?,
                    d.owner.as_ref().unwrap_or(&d.name).clone(),
                ))
            } else {
                resolve(&d.written)
            }
        })
        .collect();
    let uses = members
        .items
        .uses
        .iter()
        .map(|u| resolve(&u.written))
        .collect();
    Origins {
        #[cfg(test)]
        traces: traces.get(),
        definitions,
        uses,
    }
}
