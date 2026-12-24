//! Files that one package compiles from another package's folder. Their folder
//! does not say which dependencies they see.
use super::super::syntax::{unexpanded::Unexpanded, Module};
use super::super::{modules, OrdinaryWorkspace};
use super::ExternalPaths;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod expansions;
mod unread;
use unread::ends_with;
pub(crate) use unread::UnreadInclude;

/// Those files and the modules below them: taken by a manifest target, by
/// `#[path]`, or by `include!`.
#[derive(Default)]
pub(crate) struct Borrowed {
    /// The packages that compile each file. `None` stands for code that is in
    /// no package.
    pub(crate) by: BTreeMap<PathBuf, BTreeSet<Option<PathBuf>>>,
    pub(crate) unread: Vec<UnreadInclude>,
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
    expanded.resolve();
    let (taken, mut unread) = (expanded.taken, expanded.unread);
    let graph = Links {
        inventory: &inventory,
        declarations: all().map(|(path, links)| (path.as_path(), links)).collect(),
        taken,
    };
    let targets = workspace.borrowed_targets.iter();
    let mut pending: Vec<_> = targets
        .map(|(dir, path)| (path.clone(), true, Some(dir.as_path())))
        .collect();
    for (file, _) in all() {
        let package = workspace.package_dir(file);
        // Whether a crate starts at an unlisted file is not known.
        for directory_owned in [false, true] {
            let mut found = graph.children(file, directory_owned);
            found.retain(|(child, _)| workspace.package_dir(child) != package);
            pending.extend(found.into_iter().map(|(child, own)| (child, own, package)));
        }
    }
    let mut by: BTreeMap<PathBuf, BTreeSet<Option<PathBuf>>> = BTreeMap::new();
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
    unread.sort();
    unread.dedup();
    Borrowed { by, unread }
}

struct Links<'a> {
    inventory: &'a PathSet,
    declarations: FxHashMap<&'a Path, &'a ExternalPaths>,
    /// The files that macros and computed paths take, by the file they start at.
    taken: FxHashMap<&'a Path, Vec<(PathBuf, bool)>>,
}

impl Links<'_> {
    fn children(&self, file: &Path, directory_owned: bool) -> Vec<(PathBuf, bool)> {
        let Some(links) = self.declarations.get(file) else {
            return Vec::new();
        };
        let includes = links.includes.iter().map(|target| (target.clone(), true));
        let mut children: Vec<_> = includes.collect();
        children.extend(self.taken.get(file).into_iter().flatten().cloned());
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
    let conditional = module.conditional_paths.iter().map(|path| Module {
        path: Some(path.clone()),
        ..module.clone()
    });
    std::iter::once(module.clone())
        .chain(conditional)
        .filter_map(|declaration| {
            let child = modules::declared_file(file, &declaration, inventory, directory_owned)?;
            Some((child.to_owned(), declaration.path.is_some()))
        })
        .collect()
}

/// What a file that does not parse can take.
pub(in super::super) enum Unparsed {
    Tokens(Unexpanded),
    /// Not even tokens. Only the names of other files in the text count.
    Text(String),
}

impl ExternalPaths {
    pub(crate) fn unparsed(source: &str) -> Self {
        let unparsed = match Unexpanded::of_source(source) {
            Some(tokens) => Unparsed::Tokens(tokens),
            None => Unparsed::Text(source.to_string()),
        };
        Self {
            unparsed: Some(unparsed),
            ..Self::default()
        }
    }

    /// Adds the macros whose body takes a file, also through another macro.
    pub(crate) fn record_including_macros(&self, macros: &mut BTreeSet<String>) {
        let Some(tokens) = self.unexpanded() else {
            return;
        };
        let written = tokens.written.iter();
        macros.extend(written.filter_map(|one| one.within.clone()));
        for call in &tokens.calls {
            if macros.contains(&call.name) {
                macros.extend(call.within.clone());
            }
        }
    }

    fn unexpanded(&self) -> Option<&Unexpanded> {
        match &self.unparsed {
            Some(Unparsed::Tokens(tokens)) => Some(tokens),
            _ => self.parsed().map(|parsed| &parsed.unexpanded),
        }
    }

    fn text(&self) -> Option<&str> {
        match &self.unparsed {
            Some(Unparsed::Text(text)) => Some(text),
            _ => None,
        }
    }
}
