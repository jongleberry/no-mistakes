use super::super::{modules, OrdinaryWorkspace};
use super::ExternalPaths;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[doc(hidden)]
pub enum BuildTargetGap {
    ParseError,
    UnjudgeableInclude,
    MissingInclude,
}

impl BuildTargetGap {
    pub(crate) fn signature_impact_reason(self) -> &'static str {
        match self {
            Self::ParseError => "could not parse Rust build script file",
            Self::UnjudgeableInclude => {
                "build script contains an include! whose path cannot be statically determined"
            }
            Self::MissingInclude => "included build script file was not found",
        }
    }

    pub(crate) fn diagnostic_message(self) -> &'static str {
        match self {
            Self::ParseError => "Rust build script file could not be parsed",
            Self::UnjudgeableInclude => {
                "Rust build script contains an include! whose path cannot be statically determined"
            }
            Self::MissingInclude => "Included Rust build script file was not found",
        }
    }
}

pub(crate) fn target_files(
    workspace: &OrdinaryWorkspace,
    files: &[(PathBuf, ExternalPaths)],
    unread_files: &BTreeSet<PathBuf>,
    gaps: &mut BTreeMap<PathBuf, BuildTargetGap>,
) -> (PathSet, PathSet) {
    let inventory: PathSet = files.iter().map(|(path, _)| path.clone()).collect();
    let declarations: FxHashMap<_, _> = files
        .iter()
        .map(|(path, links)| (path.as_path(), links))
        .collect();
    let mut builds = PathSet::default();
    let mut ordinary = PathSet::default();
    let mut visited = FxHashSet::default();
    let mut build_packages: FxHashSet<&Path> = FxHashSet::default();
    let mut pending: Vec<_> = workspace
        .packages
        .iter()
        .filter_map(|(dir, pkg)| {
            let build_script = pkg.build_script.as_deref()?;
            build_packages.insert(dir.as_path());
            Some((build_script, true, true))
        })
        .collect();
    if pending.is_empty() {
        return (builds, ordinary);
    }
    let roots = workspace.target_roots.iter().filter(|path| {
        workspace
            .owner_dir(path)
            .is_some_and(|dir| build_packages.contains(dir))
    });
    pending.extend(roots.map(|path| (path.as_path(), true, false)));
    while let Some((file, directory_owned, build)) = pending.pop() {
        if !visited.insert((file, directory_owned, build)) {
            continue;
        }
        let reached = if build { &mut builds } else { &mut ordinary };
        reached.insert(file.to_owned());
        let Some((links, parsed)) = declarations
            .get(file)
            .and_then(|links| Some((links, links.parsed()?)))
        else {
            if build && !unread_files.contains(file) {
                let gap = if declarations.contains_key(file) {
                    BuildTargetGap::ParseError
                } else {
                    BuildTargetGap::MissingInclude
                };
                gaps.entry(file.to_owned()).or_insert(gap);
            }
            continue;
        };
        if build && parsed.unjudgeable_include {
            gaps.entry(file.to_owned())
                .or_insert(BuildTargetGap::UnjudgeableInclude);
        }
        for target in &links.includes {
            if workspace.owner_dir(target) != workspace.owner_dir(file) {
                continue;
            }
            // Rust resolves a fragment’s child modules beside the included file.
            match declarations.get(target.as_path()) {
                Some(child) if child.parsed().is_some() => {
                    pending.push((target.as_path(), true, build));
                }
                Some(_) => {
                    let reached = if build { &mut builds } else { &mut ordinary };
                    reached.insert(target.clone());
                    if build {
                        gaps.entry(target.clone())
                            .or_insert(BuildTargetGap::ParseError);
                    }
                }
                // Supplemental include failures have their own read, scope or parse diagnostic.
                None if !target.extension().is_some_and(|ext| ext == "rs") => {}
                None if build && !unread_files.contains(target) => {
                    gaps.entry(target.clone())
                        .or_insert(BuildTargetGap::MissingInclude);
                }
                None => {}
            }
        }
        for module in &parsed.modules {
            if let Some(child) = modules::declared_file(file, module, &inventory, directory_owned) {
                if workspace.owner_dir(child) == workspace.owner_dir(file) {
                    pending.push((child, module.path.is_some(), build));
                }
            }
        }
    }
    (builds, ordinary)
}
