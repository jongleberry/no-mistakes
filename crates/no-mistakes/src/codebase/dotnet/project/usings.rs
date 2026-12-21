use super::super::project_items::item_values;
use super::super::DirectoryBuildPath;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn evaluated_usings(items: Option<&serde_json::Value>) -> BTreeSet<String> {
    trimmed_identities(items, "Using").collect()
}

pub(super) fn evaluated_friends(items: Option<&serde_json::Value>) -> BTreeSet<String> {
    trimmed_identities(items, "InternalsVisibleTo").collect()
}

pub(super) fn evaluated_package_references(
    properties: Option<&serde_json::Value>,
    items: Option<&serde_json::Value>,
) -> BTreeSet<String> {
    let mut packages: BTreeSet<String> = trimmed_identities(items, "PackageReference").collect();
    if import_enabled(properties, "ManagePackageVersionsCentrally") {
        packages.extend(trimmed_identities(items, "GlobalPackageReference"));
    }
    packages
}

fn trimmed_identities<'a>(
    items: Option<&'a serde_json::Value>,
    item_name: &str,
) -> impl Iterator<Item = String> + 'a {
    item_values(items, item_name)
        .into_iter()
        .filter_map(|value| {
            value
                .get("Identity")
                .or_else(|| value.get("identity"))
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
        })
}

pub(super) fn apply_import_flags(
    properties: Option<&serde_json::Value>,
    project_dir: &Path,
    facts: &mut super::super::DotnetProjectFacts,
) {
    facts.import_directory_build_props = import_enabled(properties, "ImportDirectoryBuildProps");
    facts.import_directory_build_targets =
        import_enabled(properties, "ImportDirectoryBuildTargets");
    facts.directory_build_props_path = directory_build_path(
        properties,
        "DirectoryBuildPropsPath",
        "_DirectoryBuildPropsBasePath",
        "_DirectoryBuildPropsFile",
        project_dir,
    );
    facts.directory_build_targets_path = directory_build_path(
        properties,
        "DirectoryBuildTargetsPath",
        "_DirectoryBuildTargetsBasePath",
        "_DirectoryBuildTargetsFile",
        project_dir,
    );
}

fn directory_build_path(
    properties: Option<&serde_json::Value>,
    path_prop: &str,
    base_prop: &str,
    file_prop: &str,
    project_dir: &Path,
) -> DirectoryBuildPath {
    let get = |name: &str| {
        properties
            .and_then(|props| props.get(name))
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    if let Some(file) = get(file_prop) {
        return match get(base_prop) {
            Some(base) => {
                let base_dir = super::super::resolve_msbuild_path(project_dir, base);
                DirectoryBuildPath::Explicit(super::super::resolve_msbuild_path(&base_dir, file))
            }
            None => DirectoryBuildPath::Auto,
        };
    }
    get(path_prop).map_or(DirectoryBuildPath::Auto, |raw| {
        DirectoryBuildPath::Explicit(super::super::resolve_msbuild_path(project_dir, raw))
    })
}

fn import_enabled(properties: Option<&serde_json::Value>, name: &str) -> bool {
    properties
        .and_then(|props| props.get(name))
        .and_then(|value| value.as_str())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "usings_tests.rs"]
mod tests;
