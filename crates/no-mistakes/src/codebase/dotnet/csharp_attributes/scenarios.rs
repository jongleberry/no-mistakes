use super::resolve::{candidates, simple_name};
use super::{AttributeUsage, Import};
use crate::codebase::dotnet::{normalize_path, DotnetFactMap};
use crate::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) use crate::codebase::dotnet::SCENARIO_BLOCKER as BLOCKER;

// The .feature files of each project folder. A nested project owns its own files.
pub(super) fn feature_folders(all_files: &[PathBuf]) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
    let with_extension = |wanted: &'static str| {
        all_files
            .iter()
            .filter(move |path| path.extension().and_then(|ext| ext.to_str()) == Some(wanted))
            .map(|path| normalize_path(path))
    };
    let projects: FxHashSet<PathBuf> = with_extension("csproj")
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    let mut folders: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    for path in with_extension("feature") {
        let folder = path
            .ancestors()
            .skip(1)
            .find(|folder| projects.contains(*folder));
        if let Some(folder) = folder.map(Path::to_path_buf) {
            folders.entry(folder).or_default().insert(path);
        }
    }
    folders
}

// Partial binding classes can carry the attribute in another file.
pub(super) fn binding_classes(
    facts: &DotnetFactMap,
    paths: &BTreeSet<PathBuf>,
    globals: &[Import],
) -> FxHashSet<String> {
    paths
        .iter()
        .filter_map(|path| facts.files.get(path))
        .flat_map(|file| {
            file.attributes
                .non_methods
                .iter()
                .filter(|usage| named(usage, &file.attributes.local, globals, &["Binding"]))
                .filter_map(|usage| usage.owner.clone())
        })
        .collect()
}

pub(super) fn is_step(
    usage: &AttributeUsage,
    targets: &BTreeSet<String>,
    bindings: &FxHashSet<String>,
) -> bool {
    usage
        .owner
        .as_ref()
        .is_some_and(|owner| bindings.contains(owner))
        && targets.iter().any(|target| {
            matches!(
                simple_name(target),
                "Given" | "When" | "Then" | "StepDefinition"
            )
        })
}

fn named(
    usage: &AttributeUsage,
    local: &[(std::ops::Range<usize>, Import)],
    globals: &[Import],
    names: &[&str],
) -> bool {
    candidates(usage, local, globals)
        .iter()
        .any(|target| names.contains(&simple_name(target)))
}
