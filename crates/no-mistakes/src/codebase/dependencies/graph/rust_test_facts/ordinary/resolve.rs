//! Follows each used name through imports, re-exports and globs to the file
//! that declares it. A name that leads out of the workspace adds no edge. A
//! path to an undeclared name still adds the last module it reaches.
use super::super::syntax::{Parsed, ScopedPath};
use super::super::OrdinaryWorkspace;
use super::borrowed::Borrowed;
use super::names::Names;
use super::ExternalPaths;
use crate::codebase::lang_frontends::declaration_lines::ReExportAlias;
use crate::fx::{FxHashMap, PathSet};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod lookup;
mod lost;
mod reexports;
mod trace;
pub(crate) use lost::LostNames;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Found<'a> {
    Module(usize),
    Item(&'a Path, &'a str),
}

/// What the last name of a path can be. A macro and an item can share a name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Any,
    Macro,
    Other,
}

struct Trace<'n, 'a> {
    names: &'n Names<'a>,
    /// Every file on the way, in order, so that a dead end can be taken back.
    files: Vec<&'a Path>,
    // Imports being followed. An import never explains its own path.
    open: Vec<&'a ScopedPath>,
    /// The names that the module before them does not declare.
    lost: BTreeSet<String>,
}

/// The files that each file names, and what could not be followed.
pub(crate) struct Resolved {
    pub(crate) re_export_targets: BTreeMap<PathBuf, Vec<Option<Vec<PathBuf>>>>,
    pub(crate) links: Vec<(PathBuf, Targets)>,
    pub(crate) lost: Vec<LostNames>,
}

pub(crate) fn resolve_names(
    workspace: &OrdinaryWorkspace,
    files: &[(PathBuf, ExternalPaths)],
    borrowed: &Borrowed,
    re_exports: &FxHashMap<&Path, &[ReExportAlias]>,
) -> Resolved {
    let inventory: PathSet = files.iter().map(|(path, _)| path.clone()).collect();
    let mut names = Names::new(workspace, files, &inventory, &borrowed.taken);
    link_globs(&mut names);
    let mut parsed: Vec<_> = names.parsed.iter().map(|(f, p)| (*f, *p)).collect();
    parsed.sort_by_key(|(file, _)| *file);
    let links = parsed
        .into_par_iter()
        .map(|(file, parsed)| {
            let targets = file_targets(&names, file, parsed);
            (file.to_owned(), targets)
        })
        .collect();
    let mut re_export_files: Vec<_> = re_exports.iter().map(|(f, a)| (*f, *a)).collect();
    re_export_files.sort_by_key(|(file, _)| *file);
    let re_export_targets: BTreeMap<_, _> = re_export_files
        .into_par_iter()
        .map(|(file, aliases)| {
            (
                file.to_owned(),
                reexports::file_re_exports(&names, file, aliases),
            )
        })
        .collect();
    let lost = lost::lost_names(&names, &borrowed.by);
    Resolved {
        re_export_targets,
        links,
        lost,
    }
}

#[derive(Default)]
pub(crate) struct Targets {
    pub(crate) files: Vec<PathBuf>,
    pub(crate) items: Vec<(PathBuf, String)>,
}

fn file_targets<'a>(names: &Names<'a>, file: &'a Path, parsed: &'a Parsed) -> Targets {
    let Some(mounts) = names.mounts.get(file) else {
        return Targets::default();
    };
    let mut trace = Trace::new(names);
    let mut items = BTreeSet::new();
    let tests = parsed.inline.iter().flat_map(|inline| &inline.paths);
    for path in parsed.paths.iter().chain(tests).chain(&parsed.singles) {
        for &node in mounts.get(&path.scope).into_iter().flatten() {
            // Keep the declaration reached through the mounted module tree.
            // The final written segment can be an alias or an associated item.
            let mut found = trace.use_path(node, file, path);
            // Several glob paths may reach the same declaration. Adjacent
            // deduplication leaves one entry exactly when all hits agree.
            found.dedup();
            if let [Found::Item(target, name)] = found.as_slice() {
                if *target != file {
                    items.insert((*target, *name));
                }
            }
        }
    }
    let targets: BTreeSet<_> = trace.files.into_iter().filter(|f| *f != file).collect();
    Targets {
        files: targets.into_iter().map(Path::to_owned).collect(),
        items: items
            .into_iter()
            .map(|(p, n)| (p.to_owned(), n.to_owned()))
            .collect(),
    }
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
                let path = &glob.declared.path;
                let found = Trace::new(names).resolve(glob.module, glob.file, path, Kind::Any);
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
        Found::Item(..) => None,
    })
}

impl<'n, 'a> Trace<'n, 'a> {
    fn new(names: &'n Names<'a>) -> Self {
        Self {
            names,
            files: Vec::new(),
            open: Vec::new(),
            lost: BTreeSet::new(),
        }
    }

    fn use_path(&mut self, node: usize, file: &'a Path, path: &'a ScopedPath) -> Vec<Found<'a>> {
        let kind = Kind::of(path);
        let found = self.resolve(node, file, path, kind).unwrap_or_default();
        if kind == Kind::Any {
            let targets = modules(&found).map(|node| self.names.nodes[node].file);
            self.files.extend(targets);
        }
        found
    }
}
