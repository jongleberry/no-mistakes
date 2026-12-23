use super::resolve::{candidates, simple_name};
use super::{AttributeUsage, Import};
use crate::codebase::dotnet::{normalize_path, DotnetFactMap};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) const BLOCKER: &str = "Scenarios in .feature files have no class to list";

// Folders of the projects that hold a .feature file. A nested project owns its
// own files.
pub(super) fn feature_folders(all_files: &[PathBuf]) -> HashSet<PathBuf> {
    let with_extension = |wanted: &'static str| {
        all_files
            .iter()
            .filter(move |path| path.extension().and_then(|ext| ext.to_str()) == Some(wanted))
            .map(|path| normalize_path(path))
    };
    let projects: HashSet<PathBuf> = with_extension("csproj")
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    with_extension("feature")
        .filter_map(|path| {
            path.ancestors()
                .skip(1)
                .find(|folder| projects.contains(*folder))
                .map(Path::to_path_buf)
        })
        .collect()
}

// Partial binding classes can carry the attribute in another file.
pub(super) fn binding_classes(
    facts: &DotnetFactMap,
    paths: &BTreeSet<PathBuf>,
    globals: &[Import],
) -> HashSet<String> {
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
    bindings: &HashSet<String>,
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
