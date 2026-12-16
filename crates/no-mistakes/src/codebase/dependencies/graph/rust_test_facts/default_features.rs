use std::collections::BTreeSet;

// Cargo test and nextest both activate the package's default feature closure.
// Follow local feature names once, even when the feature graph contains cycles.
pub(crate) fn default_features(manifest: &toml::Value) -> (BTreeSet<&str>, bool) {
    let possible = closure(manifest, true);
    // The planner need not run on the build target. If a named selector
    // depends on platform forwarding, let Cargo evaluate the gates itself.
    let package_only = manifest.get("target").is_some() && {
        let certain = closure(manifest, false);
        ["test", "bin", "example", "bench"]
            .into_iter()
            .filter_map(|key| manifest.get(key)?.as_array())
            .flatten()
            .any(|entry| runnable(entry, &possible) && !runnable(entry, &certain))
    };
    (possible, package_only)
}

fn closure(manifest: &toml::Value, include_conditional: bool) -> BTreeSet<&str> {
    let mut active = BTreeSet::new();
    let Some(features) = manifest.get("features").and_then(toml::Value::as_table) else {
        return active;
    };
    let mut implicit: BTreeSet<_> = super::manifests::workspace_deps::dep_entries(manifest)
        .into_iter()
        .filter(|(_, spec)| spec.get("optional").and_then(toml::Value::as_bool) == Some(true))
        .map(|(alias, _)| alias)
        .collect();
    // Any explicit dep: use suppresses Cargo's implicit feature of the same name.
    for item in features
        .values()
        .filter_map(toml::Value::as_array)
        .flatten()
    {
        if let Some(alias) = item.as_str().and_then(|s| s.strip_prefix("dep:")) {
            if !features.contains_key(alias) {
                implicit.remove(alias);
            }
        }
    }
    let mut pending = vec!["default"];
    while let Some(name) = pending.pop() {
        // A weak dep?/feature only forwards the feature if dep is already active.
        if let Some((alias, _)) = name.split_once('/') {
            if implicit.contains(alias)
                && (include_conditional
                    || ["dependencies", "build-dependencies"].iter().any(|key| {
                        manifest
                            .get(*key)
                            .and_then(|deps| deps.get(alias))
                            .and_then(|dep| dep.get("optional"))
                            .and_then(toml::Value::as_bool)
                            == Some(true)
                    }))
            {
                pending.push(alias);
            }
        }
        if active.insert(name) {
            if let Some(items) = features.get(name).and_then(toml::Value::as_array) {
                pending.extend(items.iter().filter_map(toml::Value::as_str));
            }
        }
    }
    active
}

pub(crate) fn runnable(entry: &toml::Value, active: &BTreeSet<&str>) -> bool {
    entry.get("test").and_then(toml::Value::as_bool) != Some(false)
        && entry
            .get("required-features")
            .and_then(toml::Value::as_array)
            .is_none_or(|items| {
                items
                    .iter()
                    .all(|item| item.as_str().is_some_and(|name| active.contains(name)))
            })
}
