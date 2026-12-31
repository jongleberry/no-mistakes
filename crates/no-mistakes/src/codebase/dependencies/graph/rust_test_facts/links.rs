//! Resolve Rust paths in file order. Cargo plans also follow conditional
//! imports and reexports through a shared glob index.
use super::modules::{Module, ParsedFile};
use super::syntax::{Parsed, ScopedPath};
use super::RustTestFacts;
use super::{Edge, EdgeKind, NodeId, PathInterner, Resolver};
use rayon::prelude::*;
use std::path::Path;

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
    if !resolver.plan_mode {
        record_macro_module_users(files, resolver, facts);
    }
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
            facts.record_inline_tests(file, &parsed.inline, resolver);
        }
        if resolver.plan_mode {
            resolver.link(
                paths(parsed),
                file,
                interner,
                &mut facts.added_links,
                &mut edges,
            );
        }
    }
    if !resolver.plan_mode {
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

/// A declaration in invocation tokens may disappear or move during expansion.
/// Keep that uncertainty separate from real module edges and macro definitions.
fn record_macro_module_users(
    files: &[ParsedFile<'_>],
    resolver: &Resolver<'_, '_>,
    facts: &mut RustTestFacts,
) {
    let mut modules = crate::fx::fx_set();
    for &(file, owner, ref parsed) in files {
        let Some(parsed) = parsed else { continue };
        let Some(package) = resolver.packages.get(owner) else {
            continue;
        };
        if package.library.as_ref() != Some(file) {
            continue;
        }
        for written in &parsed.unexpanded.written {
            if written.within.is_none() && !written.quoted && !written.spot.in_block {
                if let Some(name) = &written.child {
                    modules.insert((owner, package.library_name.as_str(), name.as_str()));
                }
            }
        }
    }
    if modules.is_empty() {
        return;
    }
    for (file, owner, parsed) in files {
        let Some(parsed) = parsed else { continue };
        let Some(package) = resolver.packages.get(*owner) else {
            continue;
        };
        let library = package.library_name.as_str();
        if paths(parsed).any(|path| {
            let [lib, module, ..] = path.segments.as_slice() else {
                return false;
            };
            if !modules.contains(&(*owner, library, module.as_str())) {
                return false;
            }
            if path.absolute {
                return lib == library;
            }
            let current = Module {
                file,
                inline: path.scope.clone(),
            };
            match resolver
                .modules
                .block_binding(&current, path.block, lib)
                .or_else(|| resolver.modules.binding(&current, lib))
            {
                Some(Some(binding)) => {
                    matches!(binding.segments.as_slice(), [name] if name == library)
                }
                Some(None) => false,
                None => lib == library,
            }
        }) {
            facts.macro_module_users.insert((*file).clone());
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
