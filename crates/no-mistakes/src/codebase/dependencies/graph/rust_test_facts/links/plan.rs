//! A plan resolves every reference in a file before deciding which of its
//! targets are conditional. Only the ordered merge updates the reverse links.
use super::{Edge, Parsed, ParsedFile, RustTestFacts};
use rayon::prelude::*;
use std::path::Path;

pub(super) fn extend<'a, R>(
    files: &'a [ParsedFile<'a>],
    make_resolver: impl Fn() -> R + Sync + Send,
    facts: &mut RustTestFacts,
    edges: &mut Vec<Edge>,
) where
    R: Fn(&'a Path, &'a Parsed) -> (Vec<Edge>, Vec<&'a Path>),
{
    let observer = crate::diagnostics::current();
    let linked: Vec<_> = files
        .par_iter()
        .map_init(make_resolver, |resolve, (file, _, parsed)| {
            let Some(parsed) = parsed else {
                return Default::default();
            };
            crate::diagnostics::with_observer(observer.clone(), || resolve(file, parsed))
        })
        .collect();
    edges.reserve_exact(linked.iter().map(|(edges, _)| edges.len()).sum());
    for ((file, _, _), (resolved, added)) in files.iter().zip(linked) {
        edges.extend(resolved);
        for used in added {
            let users = facts.added_links.entry(used.to_owned()).or_default();
            users.insert((*file).clone());
        }
    }
}
