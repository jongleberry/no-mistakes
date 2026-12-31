//! Resolve Rust paths in file order. Cargo plans also follow conditional
//! imports and reexports through a shared glob index.
use super::modules::ParsedFile;
use super::syntax::{Parsed, ScopedPath};
use super::RustTestFacts;
use super::{Edge, EdgeKind, NodeId, PathInterner, Resolver};
use rayon::prelude::*;
use std::path::Path;

mod plan;

// Workers return borrowed destinations. Only the ordered merge builds the
// larger NodeId pairs, so we never buffer two complete edge lists at once.
pub(super) type FileLinks<'a> = (Vec<(&'a Path, EdgeKind)>, Vec<&'a Path>);

fn paths(parsed: &Parsed) -> impl Iterator<Item = &ScopedPath> {
    let inline = parsed.inline.iter().flat_map(|test| &test.paths);
    parsed.paths.iter().chain(inline)
}

pub(super) fn collect<'a: 'b, 'b>(
    files: &'a [ParsedFile<'a>],
    resolver: &Resolver<'a, 'b>,
    make_resolver: impl Fn() -> Resolver<'a, 'b> + Sync + Send,
    interner: &PathInterner,
    facts: &mut RustTestFacts,
) -> Vec<Edge> {
    let mut edges = Vec::new();
    for (file, _, parsed) in files {
        let Some(parsed) = parsed else { continue };
        if resolver.modules.test_module(file, parsed) {
            facts.test_only_modules.insert((*file).clone());
        }
        let has_tests = parsed.has_test_functions || !parsed.inline.is_empty();
        if !parsed.has_product_code {
            facts.test_only_files.insert((*file).clone());
        } else if has_tests {
            facts.files_with_tests.insert((*file).clone());
        }
        if !parsed.inline.is_empty() {
            if resolver.plan_mode {
                resolver.clear();
            }
            facts.record_inline_tests(file, &parsed.inline, resolver);
        }
    }
    if resolver.plan_mode {
        plan::extend(
            files,
            || {
                let local = make_resolver();
                move |file, parsed| local.link(paths(parsed), file)
            },
            interner,
            facts,
            &mut edges,
        );
    } else {
        edges = direct_edges(
            files,
            || {
                let local = make_resolver();
                move |file, path| local.resolve(path, file).map(|target| target.file)
            },
            interner,
        );
    }
    edges
}

// A check needs only the final target. Keep resolver scratch local to a Rayon
// job and flatten in input order, including repeated references to one target.
fn direct_edges<'a, R>(
    files: &'a [ParsedFile<'a>],
    make_resolver: impl Fn() -> R + Sync + Send,
    interner: &PathInterner,
) -> Vec<Edge>
where
    R: Fn(&'a Path, &'a ScopedPath) -> Option<&'a Path>,
{
    let observer = crate::diagnostics::current();
    files
        .par_iter()
        .map_init(make_resolver, |resolver, (file, _, parsed)| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let mut edges = Vec::new();
                let mut from = None;
                for path in parsed.iter().flat_map(paths) {
                    let Some(target) = resolver(file, path) else {
                        continue;
                    };
                    if target != file.as_path() {
                        let source = from.get_or_insert_with(|| NodeId::file_in(interner, file));
                        edges.push((
                            source.clone(),
                            NodeId::file_in(interner, target),
                            EdgeKind::RustUse,
                        ));
                    }
                }
                edges
            })
        })
        .flatten_iter()
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
