//! Files that one package compiles from another package's folder. Their folder
//! does not say which dependencies they see.
use super::super::syntax::{Module, Spot};
use super::super::{modules, OrdinaryWorkspace};
use super::ExternalPaths;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod expansions;
mod unparsed;
mod unread;
pub(super) use unparsed::Unparsed;
use unread::ends_with;
pub(crate) use unread::UnreadInclude;

/// Those files and the modules below them: taken by a manifest target, by
/// `#[path]`, or by `include!`.
#[derive(Default)]
pub(crate) struct Borrowed {
    pub(crate) by: By,
    pub(crate) unread: Vec<UnreadInclude>,
    pub(super) taken: TakenFiles,
}

/// The packages that compile each file. `None` stands for code that is in no
/// package.
pub(crate) type By = BTreeMap<PathBuf, BTreeSet<Option<PathBuf>>>;

/// The files that macros and computed paths take, by the file they start at.
pub(super) type TakenFiles = FxHashMap<PathBuf, Vec<Taken>>;

pub(super) struct Taken {
    pub(super) file: PathBuf,
    /// Whether its own modules are beside it.
    pub(super) owned: bool,
    /// Only when the modules of the file that takes it are beside that one, or
    /// only when they are not.
    pub(super) start: Option<bool>,
    /// The module that it is. An `include!` makes none.
    pub(super) child: Option<String>,
    pub(super) spot: Spot,
}

/// `unlisted` holds the files outside the listed packages that can name another
/// file, and `inventory` every Rust file.
pub(crate) fn borrowed_files(
    workspace: &OrdinaryWorkspace,
    files: &[(PathBuf, ExternalPaths)],
    unlisted: &[(PathBuf, ExternalPaths)],
    inventory: PathSet,
) -> Borrowed {
    let all = || files.iter().chain(unlisted);
    let mut expanded = expansions::Expansions::new(workspace, &inventory, all());
    let declarations = all().map(|(path, links)| (path.as_path(), links)).collect();
    let mut graph = Links {
        inventory: &inventory,
        declarations,
        taken: FxHashMap::default(),
    };
    let mut by = By::new();
    loop {
        expanded.resolve(&by);
        graph.taken = std::mem::take(&mut expanded.taken);
        let found = compilers(workspace, &graph);
        // A package that borrows the file of a macro can call the macro too.
        let done = found == by || !expanded.calls_change_with(&found);
        by = found;
        if done {
            break;
        }
    }
    let mut unread = expanded.unread;
    unread.sort();
    unread.dedup();
    for include in &mut unread {
        include.below = graph.below(include);
    }
    let taken = graph.taken;
    Borrowed { by, unread, taken }
}

fn compilers(workspace: &OrdinaryWorkspace, graph: &Links<'_>) -> By {
    let targets = workspace.borrowed_targets.iter();
    let mut pending: Vec<_> = targets
        .map(|(dir, path)| (path.clone(), true, Some(dir.as_path())))
        .collect();
    for &file in graph.declarations.keys() {
        let package = workspace.package_dir(file);
        // Whether a crate starts at an unlisted file is not known.
        for directory_owned in [false, true] {
            let mut found = graph.children(file, directory_owned);
            found.retain(|(child, _)| workspace.package_dir(child) != package);
            pending.extend(found.into_iter().map(|(child, own)| (child, own, package)));
        }
    }
    let mut by = By::new();
    let mut visited = FxHashSet::default();
    while let Some((file, directory_owned, package)) = pending.pop() {
        if workspace.package_dir(&file) == package || !visited.insert((file.clone(), package)) {
            continue;
        }
        let children = graph.children(&file, directory_owned).into_iter();
        pending.extend(children.map(|(child, own)| (child, own, package)));
        let packages = by.entry(file).or_default();
        packages.insert(package.map(Path::to_path_buf));
    }
    by
}

struct Links<'a> {
    inventory: &'a PathSet,
    declarations: FxHashMap<&'a Path, &'a ExternalPaths>,
    taken: TakenFiles,
}

impl Links<'_> {
    /// The files that come with each file that `include` can take.
    fn below(&self, include: &UnreadInclude) -> BTreeSet<PathBuf> {
        let mut found = BTreeSet::new();
        // Without an ending, it can take every file by itself.
        if include.ends_with.is_none() {
            return found;
        }
        let files = self.inventory.iter().filter(|file| include.can_take(file));
        let mut pending: Vec<_> = files.map(|file| (file.clone(), true)).collect();
        while let Some((file, directory_owned)) = pending.pop() {
            let mut children = self.children(&file, directory_owned);
            children.retain(|(child, _)| !include.can_take(child) && found.insert(child.clone()));
            pending.extend(children);
        }
        found
    }

    fn children(&self, file: &Path, directory_owned: bool) -> Vec<(PathBuf, bool)> {
        let Some(links) = self.declarations.get(file) else {
            return Vec::new();
        };
        let includes = links.includes.iter().map(|target| (target.clone(), true));
        let mut children: Vec<_> = includes.collect();
        let taken = self.taken.get(file).into_iter().flatten();
        children.extend(taken.map(|taken| (taken.file.clone(), taken.owned)));
        for module in links.parsed().into_iter().flat_map(|p| &p.modules) {
            children.extend(module_files(file, module, self.inventory, directory_owned));
        }
        children
    }
}

/// The files that `module` can be, and whether each one's own modules are
/// beside it.
fn module_files(
    file: &Path,
    module: &Module,
    inventory: &PathSet,
    directory_owned: bool,
) -> Vec<(PathBuf, bool)> {
    let declared = modules::declared_files(file, module, inventory, directory_owned, true);
    let declared = declared.into_iter();
    declared
        .map(|one| (one.file.to_owned(), one.by_path))
        .collect()
}
