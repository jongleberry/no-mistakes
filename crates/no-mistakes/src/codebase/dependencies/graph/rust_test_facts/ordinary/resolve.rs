//! Follows each used name through imports, re-exports and globs to the file
//! that declares it. A name that leads out of the workspace, or that no module
//! declares, adds no edge.
use super::super::syntax::{Parsed, ScopedPath};
use super::super::OrdinaryWorkspace;
use super::names::Names;
use super::ExternalPaths;
use crate::fx::PathSet;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod trace;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Found<'a> {
    Module(usize),
    Item(&'a Path),
}

struct Trace<'n, 'a> {
    names: &'n Names<'a>,
    files: BTreeSet<&'a Path>,
    // Imports being followed. An import never explains its own path.
    open: Vec<&'a ScopedPath>,
}

pub(crate) fn resolve_names(
    workspace: &OrdinaryWorkspace,
    files: &[(PathBuf, ExternalPaths)],
) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let inventory: PathSet = files.iter().map(|(path, _)| path.clone()).collect();
    let mut names = Names::new(workspace, files, &inventory);
    link_globs(&mut names);
    let mut parsed: Vec<_> = names.parsed.iter().map(|(f, p)| (*f, *p)).collect();
    parsed.sort_by_key(|(file, _)| *file);
    parsed
        .into_par_iter()
        .map(|(file, parsed)| {
            let targets = file_targets(&names, file, parsed);
            (file.to_owned(), targets)
        })
        .collect()
}

fn file_targets<'a>(names: &Names<'a>, file: &'a Path, parsed: &'a Parsed) -> Vec<PathBuf> {
    let Some(mounts) = names.mounts.get(file) else {
        return Vec::new();
    };
    let mut trace = Trace::new(names);
    let tests = parsed.inline.iter().flat_map(|inline| &inline.paths);
    for path in parsed.paths.iter().chain(tests).chain(&parsed.singles) {
        for &node in mounts.get(&path.scope).into_iter().flatten() {
            trace.use_path(node, file, path);
        }
    }
    trace.files.remove(file);
    trace.files.into_iter().map(Path::to_owned).collect()
}

// A glob can sit behind another glob, so repeat while a target is new. Real
// chains are short, and a longer one only leaves its last names unresolved.
const MAX_GLOB_CHAIN: usize = 16;

fn link_globs(names: &mut Names<'_>) {
    for _ in 0..MAX_GLOB_CHAIN {
        let targets: Vec<Vec<usize>> = names
            .globs
            .par_iter()
            .map(|glob| {
                let found = Trace::new(names).resolve(glob.module, glob.file, &glob.declared.path);
                modules(&found.unwrap_or_default()).collect()
            })
            .collect();
        let mut changed = false;
        for (glob, targets) in names.globs.iter_mut().zip(targets) {
            changed |= glob.targets.len() < targets.len();
            glob.targets = targets;
        }
        if !changed {
            return;
        }
    }
}

fn modules<'f>(found: &'f [Found<'_>]) -> impl Iterator<Item = usize> + 'f {
    found.iter().filter_map(|found| match found {
        Found::Module(node) => Some(*node),
        Found::Item(_) => None,
    })
}

impl<'n, 'a> Trace<'n, 'a> {
    fn new(names: &'n Names<'a>) -> Self {
        Self {
            names,
            files: BTreeSet::new(),
            open: Vec::new(),
        }
    }

    fn use_path(&mut self, node: usize, file: &'a Path, path: &'a ScopedPath) {
        let found = self.resolve(node, file, path).unwrap_or_default();
        // An expression, type or macro path ends in an item, never a module.
        if path.import != Some(false) {
            let targets = modules(&found).map(|node| self.names.nodes[node].file);
            self.files.extend(targets);
        }
    }
}
