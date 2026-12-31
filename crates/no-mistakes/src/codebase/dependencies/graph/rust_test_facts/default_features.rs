use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub struct ConditionalTargets(BTreeSet<(&'static str, String)>);

impl ConditionalTargets {
    pub fn contains(&self, flag: &'static str, name: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&(flag, name.to_owned()))
    }
}

// Cargo test and nextest both activate the package's default feature closure.
// Follow local feature names once, even when the feature graph contains cycles.
pub(crate) fn default_features(manifest: &toml::Value) -> (BTreeSet<&str>, ConditionalTargets) {
    let possible = closure(manifest, true, ["default"]);
    // The planner need not run on the build target. If a named selector
    // depends on platform forwarding, let Cargo evaluate the gates itself.
    let mut conditional = ConditionalTargets::default();
    if manifest.get("target").is_some() {
        let certain = closure(manifest, false, ["default"]);
        for flag in ["--test", "--bin", "--example", "--bench"] {
            let Some(entries) = manifest.get(&flag[2..]).and_then(toml::Value::as_array) else {
                continue;
            };
            for entry in entries {
                if runnable(entry, &possible) && !runnable(entry, &certain) {
                    if let Some(name) = entry.get("name").and_then(toml::Value::as_str) {
                        conditional.0.insert((flag, name.to_owned()));
                    }
                }
            }
        }
    }
    (possible, conditional)
}

pub(super) fn closure<'a>(
    manifest: &'a toml::Value,
    include_conditional: bool,
    seeds: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<&'a str> {
    let mut active = BTreeSet::new();
    let Some(features) = manifest.get("features").and_then(toml::Value::as_table) else {
        return seeds.into_iter().collect();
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
    let mut pending: Vec<_> = seeds.into_iter().collect();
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
