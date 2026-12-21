use super::super::project_items::item_values;
use std::collections::BTreeSet;

pub(super) fn evaluated_usings(items: Option<&serde_json::Value>) -> BTreeSet<String> {
    trimmed_identities(items, "Using").collect()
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
    facts: &mut super::super::DotnetProjectFacts,
) {
    facts.import_directory_build_props = import_enabled(properties, "ImportDirectoryBuildProps");
    facts.import_directory_build_targets =
        import_enabled(properties, "ImportDirectoryBuildTargets");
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
